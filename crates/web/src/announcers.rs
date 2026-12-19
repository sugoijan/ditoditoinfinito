//! Announcers (plan `announcers`, steps 2 and 3): ours, which
//! come with the game, listed in `announcers/index.json` (`xtask
//! gen-announcers`) and their sounds fetched from `announcers/<name>/`
//! ([`bundled`]); and the imported, each kept as
//! `ddi_library::announcer::Kept` in the `announcers` store under its key,
//! its lines' sounds in `files` under `announcer/<key>/<path>` (the path
//! relative to the announcer's folder). Only the lines spoken are stored;
//! the names no line uses stay out. Options lists them (ours first),
//! removes an imported one and speaks a line of the one chosen
//! ([`speak_sample`]); a play decodes the sounds it can speak behind its
//! prompt ([`load_voice`], step 4); song select's lines are decoded when
//! first asked for and spoken on its sound ([`announce`], step 5). What is
//! spoken is the announcer as the player's choices resolve it (its
//! language, `ddi_library::announcer::pool`): only the sounds of the
//! language chosen are ever fetched, and ours at the browser's low
//! priority, the play's music being read before them.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, VecDeque};
use std::rc::Rc;

use ddi_library::announcer::{Asked, Bundled, Index, Kept, Line, is_bundled};
use ddi_library::path::RelPathBuf;
use ddi_ui::state::settings::Values;
use ddi_platform::AudioBackend;
use ddi_session::announcer::cache::{self, Scope, Sounds};
use ddi_session::announcer::kept::{self, Listed, Plan, Read, Reading, ReplayAsk, Takes};
use ddi_session::announcer::scene::director::StagedVoice;
use ddi_session::announcer::{Bags, For, MenuSaid, MenuVoice, SharedVoice, TakeId};
use wasm_bindgen::JsValue;
use web_sys::AudioBuffer;
use web_sys::Blob;

use crate::web::audio::WebAudio;
use crate::web::idb::{self, Db, Write};

/// Key of an announcer's sound in the `files` store.
pub(crate) fn file_key(key: &str, path: &str) -> String {
    format!("announcer/{key}/{path}")
}

/// The writes that store `kept` with its sounds (`(path, blob)`),
/// replacing one of the same key.
pub(crate) fn store(kept: &Kept, sounds: Vec<(String, Blob)>) -> Result<Vec<Write>, String> {
    let key = kept.key();
    let mut writes = vec![Write::DeletePrefix {
        store: idb::FILES,
        prefix: file_key(&key, ""),
    }];
    for (path, blob) in sounds {
        writes.push(Write::Put {
            store: idb::FILES,
            key: file_key(&key, &path),
            value: blob.into(),
        });
    }
    let json = serde_json::to_string(kept).map_err(|e| e.to_string())?;
    writes.push(Write::Put {
        store: idb::ANNOUNCERS,
        key,
        value: JsValue::from_str(&json),
    });
    Ok(writes)
}

/// Every imported announcer whose record reads, and whether all did.
pub(crate) async fn all(db: &Db) -> Result<Listed, String> {
    Ok(Listed::of_records(
        db.entries(idb::ANNOUNCERS)
            .await?
            .into_iter()
            .map(|(_, v)| v.as_string()),
    ))
}

thread_local! {
    /// Ours, once read.
    static BUNDLED: RefCell<Option<Vec<Bundled>>> = const { RefCell::new(None) };
}

/// Ours, from `announcers/index.json` (fetched once a session; a failure
/// is not kept, the next call tries again).
pub(crate) async fn bundled() -> Result<Vec<Bundled>, String> {
    if let Some(b) = BUNDLED.with_borrow(Clone::clone) {
        return Ok(b);
    }
    // Revalidated each session: its hashes name the sounds.
    let text = crate::songs::fetch_text_fresh("announcers/index.json").await?;
    let index: Index =
        serde_json::from_str(&text).map_err(|e| format!("announcers/index.json: {e}"))?;
    BUNDLED.with_borrow_mut(|b| *b = Some(index.announcers.clone()));
    Ok(index.announcers)
}

/// The announcers one can choose: ours and the imported (Options orders
/// them), each as kept, whole where every record read. An error
/// (storage or ours unread) is no listing: the choice stays as it is, and
/// a replay asks for its own announcer (round R5D, [`Listed`]).
pub(crate) async fn choices() -> Result<Listed, String> {
    let ours = bundled().await?;
    let db = Db::open().await?;
    let imported = all(&db).await?;
    Ok(Listed {
        kept: ours
            .into_iter()
            .map(|b| b.kept)
            .chain(imported.kept)
            .collect(),
        whole: imported.whole,
    })
}

/// The game's language now, as an announcer's Language follows it.
fn game_language() -> &'static str {
    ddi_l10n::current().tag
}

/// Announcer `key` resolved with the player's choices for it, its script
/// run in turns (round SF: the page is never held more than a turn,
/// `script::TURN`, and its fuel decides, not this device's speed); a
/// script refused is said in the log (its folders speak instead), and
/// whether the stop was the clock's alone (`true`: not held against it,
/// a resolution kept for later is made again).
async fn resolved(kept: &Kept, key: &str, given: Option<&Values>) -> (Kept, bool) {
    let values = match given {
        Some(v) => v.clone(),
        None => crate::settings::Settings::load().announcer_params(key),
    };
    let (kept, stop) = kept
        .resolve_in_turns(&values, game_language(), || {
            gloo::timers::future::TimeoutFuture::new(0)
        })
        .await;
    let clock = stop.as_ref().is_some_and(|s| !s.stands());
    if let Some(why) = stop {
        ddi_session::announcer::script_stopped(key, &why);
    }
    (kept, clock)
}

/// The key the chosen announcer's voice is known by now (`None`: Off).
fn chosen_voice_key(settings: &crate::settings::Settings) -> Option<(String, String)> {
    let (key, values) = settings.announcer_choice()?;
    let voice = ddi_library::announcer::pool::voice_key(&key, &values, game_language());
    Some((key, voice))
}

/// Removes an imported announcer and its sounds (never one of ours).
pub(crate) async fn delete(key: &str) -> Result<(), String> {
    if is_bundled(key) {
        return Err("it comes with the game".into());
    }
    let db = Db::open().await?;
    db.write(vec![
        Write::Delete {
            store: idb::ANNOUNCERS,
            key: key.to_string(),
        },
        Write::DeletePrefix {
            store: idb::FILES,
            prefix: file_key(key, ""),
        },
    ])
    .await
}

/// Announcer `key`'s record.
async fn kept(db: &Db, key: &str) -> Result<Kept, String> {
    let json = db
        .get(idb::ANNOUNCERS, key)
        .await?
        .and_then(|v| v.as_string())
        .ok_or_else(|| format!("no announcer {key}"))?;
    serde_json::from_str(&json).map_err(|e| e.to_string())
}

/// Where an announcer's sounds are.
enum Source {
    /// The browser's storage: an imported one's.
    Stored(Db),
    /// The site: ours, in `announcers/<path>/`, each sound fetched under
    /// its hash.
    Bundled {
        path: String,
        hashes: BTreeMap<String, String>,
    },
}

/// Announcer `key`'s record as the player's choices resolve it (only
/// the sounds of the language chosen in its lines), and where its sounds
/// are.
/// And whether its script's stop was the clock's alone ([`resolved`]).
async fn open(key: &str) -> Result<(Kept, Source, bool), String> {
    open_with(key, None).await
}

/// [`open`], resolved with `given` in place of the player's choices
/// where they are given (an announcer's parameter's tile, round LR).
async fn open_with(key: &str, given: Option<&Values>) -> Result<(Kept, Source, bool), String> {
    if is_bundled(key) {
        let b = bundled()
            .await?
            .into_iter()
            .find(|b| b.kept.key() == key)
            .ok_or_else(|| format!("no announcer {key}"))?;
        let (kept, clock) = resolved(&b.kept, key, given).await;
        return Ok((
            kept,
            Source::Bundled {
                path: b.path,
                hashes: b.hashes,
            },
            clock,
        ));
    }
    let db = Db::open().await?;
    let kept = kept(&db, key).await?;
    let (kept, clock) = resolved(&kept, key, given).await;
    Ok((kept, Source::Stored(db), clock))
}

/// A line of announcer `key` (`Kept::sample`, as the player's choices
/// resolve it, or `given` ones) read: its path and its bytes (a sound preview's, round
/// PX-B, `crate::sound_preview`).
pub(crate) async fn sample_line(key: &str, given: Option<&Values>) -> Result<(String, Vec<u8>), String> {
    let (kept, source, _) = open_with(key, given).await?;
    let pick = (js_sys::Math::random() * 1e9) as usize;
    let path = kept
        .sample(pick)
        .ok_or("the announcer has no sounds")?
        .to_string();
    let bytes = sound(&source, key, &path).await?;
    Ok((path, bytes))
}

/// The bytes of announcer `key`'s take `path` (a path of its files: an
/// announcer's tag's tile, round PN).
pub(crate) async fn take_sound(key: &str, path: &str) -> Result<Vec<u8>, String> {
    let (_, source, _) = open_with(key, None).await?;
    sound(&source, key, path).await
}

/// The bytes of announcer `key`'s sound `path` (a path of
/// [`Kept::lines`]).
async fn sound(source: &Source, key: &str, path: &str) -> Result<Vec<u8>, String> {
    match source {
        Source::Stored(db) => {
            let blob: Blob = db
                .get(idb::FILES, &file_key(key, path))
                .await?
                .ok_or_else(|| format!("{path} is not stored"))?
                .into();
            crate::web::files::blob_bytes(&blob).await
        }
        Source::Bundled { path: dir, hashes } => {
            let hash = hashes.get(path).map(String::as_str);
            let url = crate::songs::bundled_url("announcers", dir, path, hash);
            crate::songs::fetch_bytes_low(&url).await
        }
    }
}

/// The bytes of our announcer `pack`'s sound `path` (the announcer
/// studio's examples).
pub(crate) async fn bundled_sound(pack: &Bundled, path: &str) -> Result<Vec<u8>, String> {
    let source = Source::Bundled {
        path: pack.path.clone(),
        hashes: pack.hashes.clone(),
    };
    sound(&source, &pack.kept.key(), path).await
}

thread_local! {
    /// The lines' turns, for the session of the page (each take heard
    /// moves them on, `ddi_session::announcer::Voice::on_heard`).
    static BAGS: RefCell<Bags> = RefCell::new(Bags::new(
        (js_sys::Math::random() * 9_007_199_254_740_991.0) as u64,
    ));
}

thread_local! {
    /// The sounds kept decoded from one play to the next, for the session
    /// of the page (round EA, B7, proposed: `ddi_session::announcer::cache`,
    /// at most [`cache::BOUND`] bytes).
    static SOUNDS: RefCell<Sounds<AudioBuffer>> = RefCell::new(Sounds::new(cache::BOUND));
}

/// The sounds kept decoded from earlier plays let go (review 6, shells
/// L1): where the game finds no voice to load (the announcer off, its
/// level None), none of them is asked for till a voice is chosen again.
pub(crate) fn let_go_of_sounds() {
    SOUNDS.with_borrow_mut(Sounds::clear);
}

/// The rate an announcer's sounds are decoded at, in Hz.
const RATE: u32 = 48_000;

/// How many of an announcer's sounds are read and decoded at once.
const AT_ONCE: usize = 4;

/// Decodes into `voice` the sounds of announcer `key` `of` a play
/// (`ddi_session::announcer::wanted`) or song select
/// (`ddi_session::announcer::menu`, the line waiting spoken once its sound
/// is in), on an offline context (no gesture needed; they play on the
/// play's or song select's, resampled if need be): [`AT_ONCE`] at a
/// time, those said first asked for first; stops once `alive` says the
/// page went.
///
/// Drawn as `takes` says; a kept play's `replay`: its own announcer
/// where it is installed, else `key` (the player's), its takes as its log
/// has them ([`ReplayAsk`]).
pub(crate) fn load_voice(
    key: String,
    of: For,
    takes: Takes,
    replay: Option<ReplayAsk>,
    voice: SharedVoice<AudioBuffer>,
    alive: Rc<Cell<bool>>,
) {
    wasm_bindgen_futures::spawn_local(async move {
        let mut key = key;
        let started = async {
            let (key, takes, choice) = match replay {
                // The play's own unless the listing says it is gone
                // ([`choices`]; one that failed says nothing of it).
                Some(r) => {
                    let listing = choices().await;
                    if let Err(e) = &listing {
                        ddi_log::warn!(
                            target: "ddi::announcer",
                            error = %ddi_session::said::js_error(e),
                            "the announcers were not listed for a replay"
                        );
                    }
                    r.decide_listed(std::mem::take(&mut key), &listing)
                }
                None => (std::mem::take(&mut key), takes, None),
            };
            let given = choice.map(|c| {
                let here = crate::settings::Settings::load().announcer_params(&key);
                kept::values_for(&c, &here)
            });
            let (kept, source, clock) = open_with(&key, given.as_ref())
                .await
                .map_err(|_| ("not opened", key.clone()))?;
            // What the sounds kept from earlier plays must have been
            // decoded for (round EA, B7).
            let settings = crate::settings::Settings::load();
            let values = given.unwrap_or_else(|| settings.announcer_params(&key));
            let scope = Scope {
                key: key.clone(),
                files: Scope::files_of(&kept),
                choices: format!("{} {values:?}", kept.choice),
                level: format!("{:?}", settings.announcer_lines),
                language: game_language().to_string(),
                rate: RATE,
            };
            // Round SF: song select's voice made on a script the clock
            // alone stopped is made again at its next line.
            if clock && of == For::Menu {
                MENU.with_borrow_mut(|m| {
                    if let Some(m) = m.as_mut().filter(|m| Rc::ptr_eq(&m.alive, &alive)) {
                        m.again = true;
                    }
                });
            }
            // A replay's own announcer: its stored takes, each checked as
            // it is read (plan `announcer-revamp`, section 2.22; round EA,
            // A2).
            let plan = Plan::make(&takes, &key, &kept, of, |draw| {
                BAGS.with_borrow_mut(|b| draw(b));
                true
            })
            .ok_or(("not opened", key.clone()))?;
            let (made, wanted) = (plan.made.clone(), &plan.wanted);
            loaded(&kept, of, wanted);
            {
                let mut v = voice.borrow_mut();
                if let Some(made) = made {
                    v.set_made(made);
                }
                let turns = kept.bag_key();
                v.on_heard(move |line, file| {
                    BAGS.with_borrow_mut(|b| b.heard(&turns, line, file));
                });
                v.set_marks(&kept.marks);
                v.expect_sounds(wanted.iter().map(|(line, files)| (*line, files.len())));
            }
            // (No offline decoder: this browser cannot decode sounds ahead.)
            let decoder = crate::web::audio::AudioDecoder::offline(RATE as f32)
                .ok_or(("not decoded", key.clone()))?;
            Ok::<_, (&'static str, String)>((
                key,
                takes.named(),
                source,
                decoder,
                plan.reading(),
                scope,
            ))
        }
        .await;
        match started {
            Ok((key, named, source, decoder, reading, scope)) => {
                let load = Rc::new(Load {
                    key,
                    scope,
                    of,
                    named,
                    voice,
                    alive,
                    source,
                    decoder,
                    reading: RefCell::new(reading),
                });
                for _ in 0..AT_ONCE {
                    wasm_bindgen_futures::spawn_local(load.clone().run());
                }
            }
            Err((kind, key)) => {
                ddi_session::announcer::not_read(&key, kind, None);
                // Song select's voice not opened (ours not listed, the
                // storage not read: round R5D) is made again at its next
                // line, as one whose script the clock stopped.
                if kind == "not opened" && of == For::Menu {
                    MENU.with_borrow_mut(|m| {
                        if let Some(m) = m.as_mut().filter(|m| Rc::ptr_eq(&m.alive, &alive)) {
                            m.again = true;
                        }
                    });
                }
            }
        }
    });
}

/// An announcer's sounds being read and decoded ([`load_voice`]).
struct Load {
    key: String,
    /// What its sounds are kept decoded for ([`SOUNDS`]).
    scope: Scope,
    of: For,
    /// Each sound's take is named ([`Takes::named`]).
    named: bool,
    voice: SharedVoice<AudioBuffer>,
    alive: Rc<Cell<bool>>,
    source: Source,
    decoder: crate::web::audio::AudioDecoder,
    /// The sounds not asked for yet, in the order asked for, each with
    /// its rank among its line's (their decodes finish in any order), a
    /// replay's stored takes checked as each is read (round EA, A2).
    reading: RefCell<Reading>,
}

impl Load {
    /// Reads and decodes the next sound left, one at a time, until none
    /// is.
    async fn run(self: Rc<Load>) {
        while self.alive.get() {
            let Some(job) = self.reading.borrow_mut().next_job() else {
                return;
            };
            let (line, rank) = (job.line, job.rank);
            let path = job.file.to_string();
            // What failed in a word or two, never what was said of it,
            // which names an imported pack's file (round BT2).
            let bytes = sound(&self.source, &self.key, &path).await.ok();
            let read = (self.reading.borrow_mut()).read(&job, bytes.as_deref(), self.named);
            let decoded = match (read, bytes) {
                (Read::Decode(take), Some(bytes)) => {
                    // Kept from an earlier play where its bytes are the
                    // same, else decoded and kept (round EA, B7).
                    let id = TakeId::of(&path, &bytes);
                    match SOUNDS.with_borrow_mut(|s| s.get(&self.scope, &id)) {
                        Some((buffer, tail)) => Ok((buffer, tail, take)),
                        None => self
                            .decoder
                            .decode(&bytes, Default::default())
                            .await
                            .map(|buffer| {
                                let tail = tail(&buffer);
                                let size = buffer.length() as usize
                                    * buffer.number_of_channels() as usize
                                    * std::mem::size_of::<f32>();
                                SOUNDS.with_borrow_mut(|s| {
                                    s.put(&self.scope, id, buffer.clone(), tail, size)
                                });
                                (buffer, tail, take)
                            })
                            .map_err(|_| "not decoded"),
                    }
                }
                (Read::Mend(mend), _) => {
                    self.voice.borrow_mut().mend(&mend);
                    continue;
                }
                _ => Err("not read"),
            };
            match decoded {
                Ok((buffer, tail, take)) => {
                    let mut voice = self.voice.borrow_mut();
                    voice.add_sound(line, Some(rank), Some(&path), take, buffer, tail);
                }
                Err(kind) => ddi_session::announcer::not_read(&self.key, kind, Some(&path)),
            }
            if self.of == For::Menu {
                speak_waiting();
            }
        }
    }
}

thread_local! {
    /// The announcer's sounds whose tails were measured this session, and
    /// the milliseconds that took (`__DDI_DEBUG.announcerTails`).
    static TAILS: Cell<(u32, f64)> = const { Cell::new((0, 0.0)) };
}

/// The tail of an announcer's sound as decoded: the seconds after its
/// voice ends (`voice-tail-v0`, `ddi_library::announcer::tail`), which
/// the voice does not count as the line being said. Its samples read
/// once, here, on the main thread.
pub(crate) fn tail(buffer: &AudioBuffer) -> f64 {
    let began = crate::web::clock::PerformanceClock::now_ms();
    let channels: Vec<Vec<f32>> = (0..buffer.number_of_channels())
        .map(|c| buffer.get_channel_data(c).unwrap_or_default())
        .collect();
    let tail = ddi_library::announcer::tail::tail(&channels, buffer.sample_rate() as u32);
    let took = crate::web::clock::PerformanceClock::now_ms() - began;
    TAILS.with(|t| {
        let (n, ms) = t.get();
        t.set((n + 1, ms + took));
    });
    tail
}

/// Song select's lines, for the announcer chosen.
struct Menu {
    voice: MenuVoice<AudioBuffer>,
    /// Its load goes on (until another announcer is chosen).
    alive: Rc<Cell<bool>>,
    /// The lines spoken (`__DDI_DEBUG.menuAnnouncer`).
    spoken: Vec<String>,
    /// Its script's stop was the clock's alone: made again at the next
    /// line (round SF).
    again: bool,
}

/// Seconds on the clock song select's lines are timed on.
fn menu_now() -> f64 {
    js_sys::Date::now() / 1000.0
}

thread_local! {
    static MENU: RefCell<Option<Menu>> = const { RefCell::new(None) };
}

/// The announcer studio's voice while its scene shows song select
/// (`crate::components::studio_page`): song select's lines are spoken
/// from it in place of the announcer chosen.
type Staged = StagedVoice<AudioBuffer>;

thread_local! {
    static STAGED: RefCell<Option<Staged>> = const { RefCell::new(None) };
}

/// The studio's voice speaks song select's lines from now (`None`: the
/// announcer chosen again).
pub(crate) fn stage(staged: Option<Staged>) {
    STAGED.with_borrow_mut(|s| *s = staged);
}

/// Speaks song select's `asked` (`UiRequest::Announce`) where the
/// announcer chosen has it (or the line it is asked with): its sounds decoded the first time (the line
/// then spoken once decoded, if that is soon), on song select's sound
/// (`crate::select_preview::speak`). The studio's voice instead while
/// it stages song select ([`stage`]).
pub(crate) fn announce(asked: Asked) {
    let line = asked.line;
    let staged = STAGED.with_borrow_mut(|s| {
        let s = s.as_mut()?;
        let (share, example) = (s.share, s.example);
        let spoke = s.voice.next_asked(asked).and_then(|(found, buffer)| {
            let volume = ddi_session::announcer::scene::example_volume(example, found, share);
            crate::select_preview::speak_staged(buffer, volume).map(|len| (found, len))
        });
        Some((s.told.clone(), spoke))
    });
    if let Some((told, spoke)) = staged {
        told(line, spoke);
        return;
    }
    let settings = crate::settings::Settings::load();
    let Some((key, voice_key)) = chosen_voice_key(&settings) else {
        let_go_of_sounds();
        return;
    };
    let fresh = MENU.with_borrow(|m| {
        m.as_ref()
            .is_none_or(|m| m.voice.key() != voice_key || m.again)
    });
    if fresh {
        let voice = SharedVoice::default();
        let alive = Rc::new(Cell::new(true));
        let old = MENU.with_borrow_mut(|m| {
            m.replace(Menu {
                voice: MenuVoice::new(voice_key.clone(), voice.clone()),
                alive: alive.clone(),
                spoken: Vec::new(),
                again: false,
            })
        });
        if let Some(old) = old {
            old.alive.set(false);
        }
        load_voice(key, For::Menu, Takes::Run, None, voice, alive);
    }
    let said = MENU.with_borrow_mut(|m| {
        Some(
            m.as_mut()?
                .voice
                .ask(asked, menu_now(), AudioBuffer::duration),
        )
    });
    speak_menu(said, &settings);
}

/// What song select's voice asks now ([`MenuSaid`]): the line it cuts
/// faded out (the start's comment over the intro), the line found
/// spoken; a line waiting behind another polled again as it may start.
fn speak_menu(said: Option<MenuSaid<AudioBuffer>>, settings: &crate::settings::Settings) {
    let Some(said) = said else {
        return;
    };
    if let Some((id, seconds)) = said.cut {
        crate::select_preview::cut(id, seconds);
    }
    if let Some((found, buffer)) = said.say
        && let Some(id) =
            crate::select_preview::speak(&buffer, settings.announcer_volume, settings.volume)
    {
        MENU.with_borrow_mut(|m| {
            if let Some(m) = m {
                m.voice.started(id);
                m.spoken.push(found.folder());
            }
        });
    }
    // A line waiting behind another: polled again soon, while it waits.
    if MENU.with_borrow(|m| m.as_ref().is_some_and(|m| m.voice.waiting())) {
        gloo::timers::callback::Timeout::new(MENU_POLL_MS, speak_waiting).forget();
    }
}

/// How often song select's line waiting is polled, milliseconds.
const MENU_POLL_MS: u32 = 50;

thread_local! {
    /// The voices loaded this session, the last few: for whom, with what
    /// choice, and the sounds asked for (`__DDI_DEBUG.announcerLoads`).
    static LOADS: RefCell<VecDeque<serde_json::Value>> = const { RefCell::new(VecDeque::new()) };
}

/// A voice's load, for the record.
fn loaded(kept: &Kept, of: For, wanted: &[(Line, Vec<RelPathBuf>)]) {
    let files: Vec<String> = wanted
        .iter()
        .flat_map(|(_, f)| f.iter().map(ToString::to_string))
        .collect();
    let entry = serde_json::json!({
        "key": kept.key(),
        "choice": kept.choice,
        "for": format!("{of:?}"),
        "files": files,
    });
    LOADS.with_borrow_mut(|l| {
        if l.len() == 8 {
            l.pop_front();
        }
        l.push_back(entry);
    });
}

/// `__DDI_DEBUG.menuAnnouncer`: song select's lines spoken this session;
/// `announcerLoads`: the voices loaded, with their choices and sounds
/// (every page's debug state carries them, `crate::web::screen::debug_into`).
pub(crate) fn debug_into(obj: &js_sys::Object) {
    LOADS.with_borrow(|l| {
        if !l.is_empty()
            && let Ok(v) = js_sys::JSON::parse(
                &serde_json::Value::Array(l.iter().cloned().collect()).to_string(),
            )
        {
            let _ = js_sys::Reflect::set(obj, &"announcerLoads".into(), &v);
        }
    });
    let (sounds, ms) = TAILS.with(Cell::get);
    if sounds > 0 {
        let tails = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&tails, &"sounds".into(), &sounds.into());
        let _ = js_sys::Reflect::set(&tails, &"ms".into(), &ms.into());
        let _ = js_sys::Reflect::set(obj, &"announcerTails".into(), &tails);
    }
    MENU.with_borrow(|m| {
        if let Some(m) = m {
            let list = js_sys::Array::new();
            for s in &m.spoken {
                list.push(&s.as_str().into());
            }
            let _ = js_sys::Reflect::set(obj, &"menuAnnouncer".into(), &list);
        }
    });
}

/// Speaks song select's line waiting, if the chosen announcer's sound
/// for it is in now and it is still due, or the line it waits behind is
/// over.
fn speak_waiting() {
    let Some((_, voice_key)) = chosen_voice_key(&crate::settings::Settings::load()) else {
        return;
    };
    let said = MENU.with_borrow_mut(|m| {
        Some(
            m.as_mut()
                .filter(|m| m.voice.key() == voice_key && m.voice.waiting())?
                .voice
                .poll(menu_now(), AudioBuffer::duration),
        )
    });
    speak_menu(said, &crate::settings::Settings::load());
}

thread_local! {
    /// What Options' last sample did: the sound spoken, or why not
    /// (`__DDI_DEBUG.options.announcer`).
    static SPOKEN: RefCell<Option<Result<String, String>>> = const { RefCell::new(None) };
}

/// What Options' last sample did.
pub(crate) fn spoken() -> Option<Result<String, String>> {
    SPOKEN.with_borrow(Clone::clone)
}

/// A sample line speaking: its own context, closed when it is dropped.
pub(crate) struct Sample(#[allow(dead_code)] Rc<RefCell<WebAudio>>);

/// Speaks a line of announcer `key` (`Kept::sample`) at `share` of the
/// music volume `volume` on a context made now (call it inside the
/// press: Safari starts one only there); the line is read and decoded
/// after, and dropped unheard if the sample is dropped meanwhile.
pub(crate) fn speak_sample(key: &str, volume: f32, share: f32) -> Result<Sample, String> {
    let audio = WebAudio::new()?;
    audio.resume_now();
    audio.set_master_volume(volume);
    let audio = Rc::new(RefCell::new(audio));
    let weak = Rc::downgrade(&audio);
    let key = key.to_string();
    let decoder = audio.borrow().decoder();
    wasm_bindgen_futures::spawn_local(async move {
        // Each failure with its kind for the log, what was said of it
        // for the debug state alone (it may name an imported pack's file).
        let said = |kind: &'static str| move |e: String| (kind, e);
        let spoke = async {
            let (kept, source, _) = open(&key).await.map_err(said("not opened"))?;
            let pick = (js_sys::Math::random() * 1e9) as usize;
            let path = kept
                .sample(pick)
                .ok_or(("no sounds", "the announcer has no sounds".to_string()))?
                .to_string();
            let bytes = sound(&source, &key, &path)
                .await
                .map_err(said("not read"))?;
            decoder.resume().await;
            let buffer = decoder
                .decode(&bytes, Default::default())
                .await
                .map_err(said("not decoded"))?;
            let Some(audio) = weak.upgrade() else {
                return Err(("left", "left before it was decoded".to_string()));
            };
            let mut audio = audio.borrow_mut();
            let at = audio.context().current_time() + 0.05;
            audio
                .play_voice(&buffer, at, share)
                .map_err(said("not played"))?;
            Ok(path)
        }
        .await;
        if let Err((kind, _)) = &spoke {
            ddi_session::announcer::sample_not_played(&key, kind);
        }
        SPOKEN.with_borrow_mut(|s| *s = Some(spoke.map_err(|(_, e)| e)));
    });
    Ok(Sample(audio))
}
