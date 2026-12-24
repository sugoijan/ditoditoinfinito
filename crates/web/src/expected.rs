//! A chart's expectation by part made off the page's thread, for the
//! announcer's experimental remarks (round E5b, `ddi_ui::state::expected`;
//! every choice PROPOSED): asked as a play's chart is read
//! (`GameCanvas`, behind the start prompt) where the choice is not
//! today's; the chart written alone as a simfile
//! (`ratings::rating_simfile`) with its parts' bounds, sent to a rating
//! worker of its own (`crates/msd-worker`, the ratings' compiled module,
//! `crate::ratings::worker_parts`), and the ten levels put back by the
//! chart's digest. The worker ends once nothing has waited for
//! [`IDLE_MS`]. Nothing here runs on a play's frame: the write is at the
//! chart's reading, and a play reads what is there as it begins. A
//! failure (the worker lost, never ready or never answering, an answer
//! that does not read) is logged once by its kind, fixed English words
//! (`ddi::announcer`, a warning; no address, no song), and named again by
//! the play that falls back on it. A lost worker's charts are asked again
//! at their next prompt; one that failed by itself is not ([`gave_up`]).
//!
//! The same worker makes the curves of the player's level, which a
//! chart's first two plays read in the usual's place (round MC,
//! `ddi_ui::state::expected::level`; [`make_level`]): the charts first
//! played, one song at a time and none during a play, so that a prompt's
//! chart waits for one song at most, and the song list's ratings, whose
//! worker is another, for none. A share's song is not fetched for it, and
//! a kept folder not asked for: their charts are left out.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::future::poll_fn;
use std::pin::pin;
use std::rc::Rc;
use std::task::Poll;

use ddi_chart::{ChartDigest, Song};
use ddi_ui::state::expected::level::{self, Curve, Job};
use ddi_ui::state::expected::{self, Levels, Missing, PartPoints};
use gloo::timers::callback::Timeout;
use gloo::timers::future::TimeoutFuture;
use js_sys::{Array, Object, Reflect};
use wasm_bindgen::prelude::*;

use crate::ratings::{IDLE_MS, READ_MS, READY_MS};
use crate::songs::Library;
use crate::web::wasm_worker::{Running, answer_awaited, files_awaited};

/// What the worker is asked to make.
enum What {
    /// A chart's expectation by part.
    Chart(ChartDigest),
    /// The curves of a song's charts, for the player's level.
    Level(Job),
}

/// A chart, or a song for the level, asked of the worker.
struct Asked {
    what: What,
    /// Its answer's timer ([`answer_awaited`]), from when it was sent: none
    /// while it waits for the worker to be ready, which has times of its
    /// own ([`files_awaited`], [`READY_MS`]).
    late: Option<Timeout>,
}

/// The worker's files being fetched.
struct Start {
    /// Its number, so that files that come once it was given up start
    /// nothing.
    n: u32,
    /// Its timer ([`files_awaited`]), kept here so it goes with it.
    _late: Timeout,
}

#[derive(Default)]
struct State {
    /// The worker running, its start's timer with it
    /// (`Running::ready_within`).
    worker: Option<Running>,
    /// The timer that ends it, where nothing waits ([`IDLE_MS`]): one,
    /// gone as anything is asked.
    idle: Option<Timeout>,
    starting: Option<Start>,
    /// Sent or waiting to be, by its message's id.
    asked: HashMap<u32, Asked>,
    queued: Vec<Object>,
    next: u32,
    /// Charts made, and the worker's time making them, ms.
    made: u32,
    ms: f64,
    /// The level's songs made, and the worker's time making them, ms.
    level_made: u32,
    level_ms: f64,
    /// The library as the level's run first looked a song up in it by
    /// content ([`run_library`]): gone with the run.
    library: Option<Rc<Library>>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
    /// A play is on: nothing is made for the level.
    static PLAYING: Cell<bool> = const { Cell::new(false) };
}

/// Chart `chart` of `song` is to be read by part (`expected::to_make`
/// said so, with its `digest`): written and sent to the worker.
pub(crate) fn make(song: &Song, chart: usize, digest: ChartDigest) {
    let bounds = expected::bounds(song, chart);
    let (text, written) = ddi_ui::state::ratings::rating_simfile(song, &[chart]);
    if written.first().map(|w| w.1) != Some(digest) {
        gave_up(digest, "the chart was not written");
        return;
    }
    let msg = Object::new();
    let set = |k: &str, v: &JsValue| {
        let _ = Reflect::set(&msg, &JsValue::from_str(k), v);
    };
    set("text", &JsValue::from_str(&text));
    set("ext", &JsValue::from_str("ssc"));
    set("expect", &JsValue::from(0.0));
    let b = Array::new();
    for at in bounds {
        b.push(&JsValue::from(at as f64));
    }
    set("bounds", &b);
    send(What::Chart(digest), msg);
}

/// A play is on (nothing is made for the level) or over (it goes on).
pub(crate) fn set_playing(on: bool) {
    PLAYING.set(on);
    make_level();
}

/// The curves the player's level wants made, one song after another
/// ([`next_level`]; none where the choice asks for no level). Called as
/// the history changes, a page shows and a play ends or begins: the
/// library is read anew from here on.
pub(crate) fn make_level() {
    STATE.with_borrow_mut(|s| s.library = None);
    if level::wanted() {
        next_level();
    }
}

/// The next song of the level's run (`level::next`) read and sent to the
/// worker, whose answer calls this again; the run over where there is
/// none. A song never read is left out in time ([`in_time`]).
fn next_level() {
    let plays = crate::history::plays();
    let Some(job) = level::next(&plays.history(), plays.loaded(), PLAYING.get()) else {
        STATE.with_borrow_mut(|s| s.library = None);
        return;
    };
    wasm_bindgen_futures::spawn_local(async move {
        let Some(text) = in_time(level_text(&job)).await else {
            ddi_log::warn!(
                target: "ddi::announcer",
                "a song was not read in time for the player's level: it is left out"
            );
            level::done(&job, &[]);
            next_level();
            return;
        };
        if PLAYING.get() {
            level::give_back(&job);
            STATE.with_borrow_mut(|s| s.library = None);
            return;
        }
        let Some((text, ext)) = text else {
            // Not read: its charts left out, and the next song's turn.
            level::done(&job, &[]);
            next_level();
            return;
        };
        let msg = Object::new();
        let set = |k: &str, v: &JsValue| {
            let _ = Reflect::set(&msg, &JsValue::from_str(k), v);
        };
        set("text", &JsValue::from_str(&text));
        set("ext", &JsValue::from_str(&ext));
        let place = Array::new();
        for d in &job.digests {
            place.push(&JsValue::from_str(&d.to_string()));
        }
        set("place", &place);
        send(What::Level(job), msg);
    });
}

/// What `read` comes to; none where it has not in [`READ_MS`], and it is
/// then given up (dropped: its answer, if it comes, is for nothing).
async fn in_time<T>(read: impl Future<Output = T>) -> Option<T> {
    let mut read = pin!(read);
    let mut late = pin!(TimeoutFuture::new(READ_MS));
    poll_fn(|cx| match read.as_mut().poll(cx) {
        Poll::Ready(came) => Poll::Ready(Some(came)),
        Poll::Pending => late.as_mut().poll(cx).map(|()| None),
    })
    .await
}

/// `job`'s song as a simfile's text and its extension: as it was imported
/// where it is one, else written ([`ddi_ui::state::ratings::rating_simfile`]);
/// where the song is gone, or a share's (which would be fetched), one of
/// the library's with a chart of the same contents.
async fn level_text(job: &Job) -> Option<(String, String)> {
    let mut tried = None;
    if crate::share::parse_song_id(&job.song).is_none() {
        tried = level_text_of(&job.song, job).await;
    }
    if tried.is_none()
        && let Some(library) = run_library().await
        && let Some(id) = library.id_by_digest(&job.digests)
        && id != job.song
    {
        tried = level_text_of(&id, job).await;
    }
    tried
}

/// The library, read once for the level's run (every record of it, for
/// each song gone, before): a song imported since is not found until the
/// next run ([`make_level`]). One whose imported songs did not read is
/// not kept.
async fn run_library() -> Option<Rc<Library>> {
    if let Some(library) = STATE.with_borrow(|s| s.library.clone()) {
        return Some(library);
    }
    let library = Rc::new(Library::load().await.ok()?);
    if library.imported_error.is_none() {
        STATE.with_borrow_mut(|s| s.library = Some(library.clone()));
    }
    Some(library)
}

async fn level_text_of(id: &str, job: &Job) -> Option<(String, String)> {
    if let Ok(text) = crate::songs::chart_text(id).await {
        return Some(text);
    }
    let song = crate::songs::load_chart(id).await.ok()?;
    let charts: Vec<usize> = (0..song.charts.len())
        .filter(|&i| job.digests.contains(&song.chart_digest(i)))
        .collect();
    let (text, _) = ddi_ui::state::ratings::rating_simfile(&song, &charts);
    Some((text, "ssc".to_string()))
}

/// Sends `msg` (`what`'s, its id not set yet) to the worker, started
/// where there is none.
fn send(what: What, msg: Object) {
    let id = STATE.with_borrow_mut(|s| {
        s.idle = None;
        s.next = s.next.wrapping_add(1);
        s.asked.insert(s.next, Asked { what, late: None });
        s.next
    });
    let _ = Reflect::set(&msg, &JsValue::from_str("id"), &JsValue::from(id));
    let posted = STATE.with_borrow_mut(|s| match &s.worker {
        Some(w) if w.ready => {
            let sent = w.worker.post_message(&msg).is_ok();
            if let Some(asked) = s.asked.get_mut(&id) {
                asked.late = Some(answer_awaited(unanswered));
            }
            sent
        }
        _ => {
            s.queued.push(msg);
            true
        }
    });
    if !posted {
        lost("the rating worker took no chart");
        return;
    }
    if STATE.with_borrow(|s| s.worker.is_none() && s.starting.is_none()) {
        start();
    }
}

/// What was sent had no answer in time.
fn unanswered() {
    lost("the rating worker did not answer in time");
}

/// Fetches the worker's files, then starts it.
fn start() {
    let n = STATE.with_borrow_mut(|s| {
        s.next = s.next.wrapping_add(1);
        s.starting = Some(Start {
            n: s.next,
            _late: files_awaited(|| {
                lost("the rating worker was not fetched in time");
            }),
        });
        s.next
    });
    wasm_bindgen_futures::spawn_local(async move {
        let parts = crate::ratings::worker_parts().await;
        // Given up since, and perhaps started again.
        if STATE.with_borrow(|s| s.starting.as_ref().is_none_or(|start| start.n != n)) {
            return;
        }
        let started = parts.and_then(|(module, glue, wasm, boot)| {
            crate::web::wasm_worker::spawn(
                &boot,
                &glue,
                &wasm,
                &module,
                "the rating worker",
                heard,
                |_| lost("the rating worker failed"),
            )
        });
        match started {
            Ok(running) => STATE.with_borrow_mut(|s| {
                s.starting = None;
                // This worker's alone: one ended idle and another started
                // since keeps its own time (review 8).
                s.worker = Some(running.ready_within(READY_MS, || {
                    lost("the rating worker did not start in time");
                }));
            }),
            Err(_) => lost("the rating worker could not start"),
        }
    });
}

/// The worker is gone, or never came (`why`: its kind): what it was asked
/// failed (asked again with the next play's chart).
fn lost(why: &'static str) {
    let (ran, asked) = STATE.with_borrow_mut(|s| {
        let ran = s.worker.take().is_some_and(|w| w.ready);
        s.idle = None;
        s.starting = None;
        s.queued.clear();
        (
            ran,
            s.asked.drain().map(|(_, a)| a.what).collect::<Vec<_>>(),
        )
    });
    let mut charts = Vec::new();
    for what in asked {
        match what {
            What::Chart(digest) => charts.push(digest),
            // Lost over this song: left out, and the others go on. Never
            // started: no level this session (each song would try again).
            What::Level(job) if ran => level::done(&job, &[]),
            What::Level(job) => level::stop(&job),
        }
    }
    failed(&charts, why);
    make_level();
}

/// `charts`' expectations failed (`why`: its kind, fixed English words;
/// the worker's own words, which may hold an address, never): one
/// warning, and the failure put back for each.
fn failed(charts: &[ChartDigest], why: &'static str) {
    ddi_log::warn!(
        target: "ddi::announcer",
        reason = why,
        charts = charts.len(),
        "the remarks' expectation failed"
    );
    for &d in charts {
        expected::put(d, Err(Missing::Failed(why.to_string())));
    }
}

/// Where nothing waits now, ends the worker in [`IDLE_MS`] unless
/// something is asked before.
fn idle_later() {
    STATE.with_borrow_mut(|s| {
        if s.asked.is_empty() {
            s.idle = Some(Timeout::new(IDLE_MS, || {
                STATE.with_borrow_mut(|s| {
                    s.idle = None;
                    s.worker = None;
                });
            }));
        }
    });
}

/// Chart `digest`'s expectation failed (`why`, as [`failed`]'s) for a
/// reason of the chart's own (its text, or the worker's answer to it):
/// said once, not asked again this session.
fn gave_up(digest: ChartDigest, why: &'static str) {
    failed(&[digest], why);
    expected::give_up(digest, why);
}

/// What the worker said.
fn heard(data: JsValue) {
    let get = |k: &str| Reflect::get(&data, &JsValue::from_str(k)).ok();
    if get("ready").is_some_and(|v| v.is_truthy()) {
        let failed = STATE.with_borrow_mut(|s| {
            let queued = std::mem::take(&mut s.queued);
            // Every chart asked so far is one of these, sent now.
            for asked in s.asked.values_mut() {
                asked.late = Some(answer_awaited(unanswered));
            }
            s.worker.as_mut().is_some_and(|w| !w.now_ready(&queued))
        });
        if failed {
            lost("the rating worker took no chart");
        }
        return;
    }
    if get("failed").and_then(|f| f.as_string()).is_some() {
        lost("the rating worker could not start");
        return;
    }
    let Some(id) = get("id").and_then(|v| v.as_f64()).map(|v| v as u32) else {
        return;
    };
    let Some(Asked { what, .. }) = STATE.with_borrow_mut(|s| s.asked.remove(&id)) else {
        return;
    };
    let digest = match what {
        What::Chart(digest) => digest,
        What::Level(job) => {
            placed(&job, &data);
            return;
        }
    };
    if let Some(ms) = get("ms").and_then(|v| v.as_f64()) {
        STATE.with_borrow_mut(|s| {
            s.made += 1;
            s.ms += ms;
        });
    }
    let read: Option<ChartDigest> = get("digest")
        .and_then(|d| d.as_string())
        .and_then(|d| d.parse().ok());
    if get("error").is_some_and(|v| v.is_string()) {
        // The worker's error reading the chart's text, which it answers
        // with no digest (so before the digest's check, or it would be
        // said as another chart read back): its words may name the
        // chart's own text, so its kind alone.
        gave_up(digest, "the chart did not read");
    } else if read != Some(digest) {
        gave_up(digest, "the chart read back is another");
    } else if let Some(why) = get("outside").and_then(|v| v.as_string()) {
        expected::put(digest, Err(Missing::Outside(why)));
    } else if let Some(levels) = get("levels")
        .filter(|v| v.is_object())
        .and_then(|v| levels_of(&Array::from(&v)))
    {
        expected::put(digest, Ok(levels));
    } else {
        gave_up(digest, "the worker's answer did not read");
    }
    idle_later();
}

/// The worker's answer `data` to the level's `job`: its charts' curves (one
/// not answered, or of a text that did not read, left out), and the next
/// song's turn.
fn placed(job: &Job, data: &JsValue) {
    let get = |k: &str| Reflect::get(data, &JsValue::from_str(k)).ok();
    if let Some(ms) = get("ms").and_then(|v| v.as_f64()) {
        STATE.with_borrow_mut(|s| {
            s.level_made += 1;
            s.level_ms += ms;
        });
    }
    let made: Vec<Curve> = get("placed")
        .filter(|v| v.is_object())
        .map(|v| Array::from(&v))
        .into_iter()
        .flat_map(|a| a.to_vec())
        .filter_map(|entry| {
            let entry = Array::from(&entry);
            let digest = entry.get(0).as_string()?.parse().ok()?;
            let curve: Option<Vec<f64>> = Some(entry.get(1))
                .filter(|v| v.is_object())
                .map(|v| Array::from(&v).iter().filter_map(|v| v.as_f64()).collect());
            Some((digest, curve.and_then(|c| c.try_into().ok())))
        })
        .collect();
    level::done(job, &made);
    next_level();
    idle_later();
}

/// Ten flat arrays of `points, most, trend_sd` as the levels.
fn levels_of(a: &Array) -> Option<Levels> {
    if a.length() != 10 {
        return None;
    }
    let mut levels: Levels = Default::default();
    for (k, level) in levels.iter_mut().enumerate() {
        let flat: Vec<f64> = Array::from(&a.get(k as u32))
            .iter()
            .filter_map(|v| v.as_f64())
            .collect();
        if !flat.len().is_multiple_of(3) {
            return None;
        }
        *level = flat
            .chunks(3)
            .map(|c| PartPoints {
                points: c[0],
                most: c[1],
                trend_sd: c[2],
            })
            .collect();
    }
    Some(levels)
}

/// `__DDI_DEBUG.expected`: charts made this session and the worker's time.
pub(crate) fn debug_into(obj: &Object) {
    let (made, ms, waiting) = STATE.with_borrow(|s| (s.made, s.ms, s.asked.len()));
    let o = Object::new();
    let set = |k: &str, v: &JsValue| {
        let _ = Reflect::set(&o, &JsValue::from_str(k), v);
    };
    set("made", &JsValue::from(made));
    set("ms", &JsValue::from(ms));
    set("waiting", &JsValue::from(waiting as u32));
    // The player's level: only where the choice asks for one.
    if level::wanted() {
        let l = Object::new();
        let set = |k: &str, v: &JsValue| {
            let _ = Reflect::set(&l, &JsValue::from_str(k), v);
        };
        let (known, out, busy, over) = level::status();
        set("known", &JsValue::from(known as u32));
        set("out", &JsValue::from(out as u32));
        set("busy", &JsValue::from(busy as u32));
        set("over", &JsValue::from(over));
        let (songs, ms) = STATE.with_borrow(|s| (s.level_made, s.level_ms));
        set("songs", &JsValue::from(songs));
        set("ms", &JsValue::from(ms));
        let _ = Reflect::set(&o, &JsValue::from_str("level"), &l);
    }
    let _ = Reflect::set(obj, &JsValue::from_str("expected"), &o);
}
