//! Chart ratings (MSD) made in the background on the web
//! (`ddi_ui::state::ratings`, plan `msd-ratings`): an imported
//! song's simfile read from the library (`crate::songs::chart_text`) and
//! handed to the rating worker (`crates/msd-worker`, built by Trunk beside
//! the app, its files named by their hash: `xtask stage-msd`, index.html's
//! `ddi-msd-worker` meta), which parses and rates it off the page's
//! thread. One song at a time, only while an option wants ratings
//! ([`kick`], at boot and on every route), none started while a play runs
//! (`crate::history::set_playing`); the worker is started with the first
//! song and ended once nothing has waited for [`IDLE_MS`]. A song that is
//! not read in time waits behind the others and is given up after a few
//! tries ([`unread`]); one the worker never answers is given up at once,
//! the next given to another worker ([`unanswered`]); where the worker's
//! files never come, no more is rated this session ([`lost`]).
//!
//! `__DDI_DEBUG.ratings` says where it stands ([`debug_into`]).

use std::cell::RefCell;
use std::future::poll_fn;
use std::pin::pin;
use std::task::Poll;

use ddi_ui::state::ratings::{self, Job, Rated};
use gloo::timers::callback::Timeout;
use gloo::timers::future::TimeoutFuture;
use js_sys::{Array, Object, Reflect, WebAssembly};
use wasm_bindgen::prelude::*;

use crate::web::wasm_worker::{ANSWER_MS, Running, answer_awaited, files_awaited};

/// How often a song is looked for while none is being rated, ms.
const TICK_MS: u32 = 400;

/// How long the worker stays once nothing waits, ms (this one and the
/// expectations', `crate::expected`).
pub(crate) const IDLE_MS: u32 = 10_000;

/// How long a song may take to be read for its rating, or for the
/// player's level (`crate::expected`), ms (PROPOSED): as long as the
/// worker may take to answer it. A read may wait for ever: the database's
/// opening on another tab, a kept folder's file, a share's download.
const READ_MS: u32 = ANSWER_MS;

/// What `read` comes to; none where it has not in [`READ_MS`], and it is
/// then given up (dropped: its answer, if it comes, is for nothing).
pub(crate) async fn in_time<T>(read: impl Future<Output = T>) -> Option<T> {
    let mut read = pin!(read);
    let mut late = pin!(TimeoutFuture::new(READ_MS));
    poll_fn(|cx| match read.as_mut().poll(cx) {
        Poll::Ready(came) => Poll::Ready(Some(came)),
        Poll::Pending => late.as_mut().poll(cx).map(|()| None),
    })
    .await
}

/// How long the worker may take to say it is ready, ms (either one).
pub(crate) const READY_MS: u32 = 25_000;

/// Each chart written for the worker (`ratings::rating_simfile`): its place
/// in the song and its digest.
type Written = Vec<(usize, ddi_chart::ChartDigest)>;

#[derive(Default)]
struct State {
    module: Option<WebAssembly::Module>,
    boot: Option<String>,
    /// The worker running, its start's timer with it
    /// (`Running::ready_within`).
    worker: Option<Running>,
    /// The song being read or rated, and its message once read (sent when
    /// the worker is ready).
    busy: Option<(u32, String)>,
    /// Its timer: while the worker's files are fetched for it theirs
    /// ([`files_awaited`]), from when it was sent its answer's
    /// ([`answer_awaited`]); none while it is read ([`in_time`]) or waits
    /// for the worker to be ready ([`READY_MS`]), which have times of
    /// their own.
    late: Option<Timeout>,
    /// Where the song being rated is no simfile (a Dancing☆Onigiri work,
    /// an FFR level): its charts as written for the worker.
    written: Option<Written>,
    queued: Option<Object>,
    next: u32,
    /// A tick is scheduled.
    ticking: bool,
    /// When the worker last had a song (`performance.now()`).
    last_busy: f64,
    /// Why no worker starts, once one did not: songs then keep their own
    /// numbers.
    broken: Option<String>,
    /// Songs the worker rated, and its time doing so, ms.
    songs: u32,
    ms: f64,
    /// Charts the worker estimated, and its time doing so, ms.
    estimated: u32,
    estimate_ms: f64,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
}

fn now() -> f64 {
    web_sys::window()
        .and_then(|w| w.performance())
        .map_or(0.0, |p| p.now())
}

/// Starts looking for songs to rate where an option wants ratings (at
/// boot, and on every route, `App::show`: an option turned On in Options
/// starts them on the way back; before round Z1 only the boot did, and
/// imported songs were never rated until the page was loaded again).
pub(crate) fn kick() {
    if !ratings::wanted() {
        return;
    }
    let start = STATE.with_borrow_mut(|s| !std::mem::replace(&mut s.ticking, true));
    if start {
        schedule(0);
    }
}

fn schedule(ms: u32) {
    Timeout::new(ms, tick).forget();
}

/// Takes the next song where none is being rated, and ends the worker
/// once idle; stops when no option wants ratings.
fn tick() {
    if !ratings::wanted() {
        STATE.with_borrow_mut(|s| {
            s.ticking = false;
            if s.busy.is_none() {
                s.worker = None;
            }
        });
        return;
    }
    let busy = STATE.with_borrow(|s| s.busy.is_some());
    if !busy && let Some(job) = ratings::next() {
        rate(job);
    }
    STATE.with_borrow_mut(|s| {
        if s.busy.is_none() && s.worker.is_some() && now() - s.last_busy > f64::from(IDLE_MS) {
            s.worker = None;
        }
    });
    schedule(TICK_MS.max(crate::perf::msd_slow_ms()));
}

/// Reads `job`'s simfile and hands it to the worker.
fn rate(job: Job) {
    if STATE.with_borrow(|s| s.broken.is_some()) {
        ratings::done(&job.song, Vec::new());
        return;
    }
    let id = STATE.with_borrow_mut(|s| {
        s.next = s.next.wrapping_add(1);
        let id = s.next;
        s.busy = Some((id, job.song.clone()));
        s.late = None;
        s.written = None;
        s.last_busy = now();
        id
    });
    wasm_bindgen_futures::spawn_local(async move {
        let Some(read) = in_time(read_song(&job)).await else {
            unread(id, job);
            return;
        };
        let Some((text, ext, written)) = read else {
            finish(id, Vec::new());
            return;
        };
        // Written anew: each asked by its place in what was written.
        let (charts_asked, estimates_asked): (Vec<usize>, Vec<usize>) = match &written {
            Some(w) => {
                let at = |want: &[usize]| -> Vec<usize> {
                    w.iter()
                        .enumerate()
                        .filter(|(_, (index, _))| want.contains(index))
                        .map(|(k, _)| k)
                        .collect()
                };
                (at(&job.charts), at(&job.estimates))
            }
            None => (job.charts.clone(), job.estimates.clone()),
        };
        // The worker lost since, and the song with it: another may be on
        // by now.
        let given_up = STATE.with_borrow_mut(|s| {
            if s.busy.as_ref().is_none_or(|(busy, _)| *busy != id) {
                return true;
            }
            s.written = written;
            false
        });
        if given_up {
            return;
        }
        let msg = Object::new();
        let set = |k: &str, v: &JsValue| {
            let _ = Reflect::set(&msg, &JsValue::from_str(k), v);
        };
        set("id", &JsValue::from(id));
        set("text", &JsValue::from_str(&text));
        set("ext", &JsValue::from_str(&ext));
        let places = |asked: &[usize]| {
            let a = Array::new();
            for c in asked {
                a.push(&JsValue::from(*c as f64));
            }
            a
        };
        set("charts", &places(&charts_asked));
        set("estimates", &places(&estimates_asked));
        if let Err(e) = ensure_worker().await {
            lost("the rating worker could not start", Some(&e));
            return;
        }
        let posted = STATE.with_borrow_mut(|s| match &s.worker {
            Some(w) if w.ready => {
                let sent = w.worker.post_message(&msg).is_ok();
                s.late = Some(answer_awaited(unanswered));
                Some(sent)
            }
            Some(_) => {
                s.queued = Some(msg.clone());
                None
            }
            None => Some(false),
        });
        if posted == Some(false) {
            finish(id, Vec::new());
        }
    });
}

/// `job`'s song as a simfile's text and its extension, with its charts
/// where they had to be written as one; none where it could not be read.
async fn read_song(job: &Job) -> Option<(String, String, Option<Written>)> {
    if let Ok((text, ext)) = crate::songs::chart_text(&job.song).await {
        return Some((text, ext, None));
    }
    // A Dancing☆Onigiri work or an FFR level (round Y3): read as a play
    // reads it, its four-lane charts (generated versions among them)
    // written as a simfile the worker reads, their numbers put back by
    // their own digests. Its charts to estimate (originals alone) written
    // with them.
    let song = crate::songs::load_chart(&job.song).await.ok()?;
    let mut all = job.charts.clone();
    all.extend(job.estimates.iter().filter(|i| !job.charts.contains(i)));
    let (text, written) = ratings::rating_simfile(&song, &all);
    Some((text, "ssc".to_string(), Some(written)))
}

/// The song of `id` is not on any more: its id in the library and its
/// charts as written; none where it was not on.
fn take_busy(id: u32) -> Option<(String, Option<Written>)> {
    STATE.with_borrow_mut(|s| {
        let (_, song) = s.busy.take_if(|(busy, _)| *busy == id)?;
        s.queued = None;
        s.late = None;
        s.last_busy = now();
        Some((song, s.written.take()))
    })
}

/// The song of `id` done (its charts' numbers, none where it could not be
/// rated).
fn finish(id: u32, rated: Vec<Rated>) {
    if let Some((song, written)) = take_busy(id) {
        let rated = match written {
            Some(w) => ratings::placed(rated, &w),
            None => rated,
        };
        ratings::done(&song, rated);
    }
}

/// The rating worker's compiled module, its glue's and its file's
/// addresses and its boot script's (compiled once a session): what
/// [`ensure_worker`] starts, and the expectations' worker too
/// (`crate::expected`, round E5b).
pub(crate) async fn worker_parts() -> Result<(WebAssembly::Module, String, String, String), String>
{
    let (glue, wasm) = crate::web::wasm_worker::urls("ddi-msd-worker", "msd-worker");
    let module = match STATE.with_borrow(|s| s.module.clone()) {
        Some(m) => m,
        None => {
            let m = crate::web::wasm_worker::compile(&wasm, "the rating worker").await?;
            STATE.with_borrow_mut(|s| s.module = Some(m.clone()));
            m
        }
    };
    let boot = match STATE.with_borrow(|s| s.boot.clone()) {
        Some(b) => b,
        None => {
            let b = crate::web::wasm_worker::boot_url("failed", "the rating worker")?;
            STATE.with_borrow_mut(|s| s.boot = Some(b.clone()));
            b
        }
    };
    Ok((module, glue, wasm, boot))
}

async fn ensure_worker() -> Result<(), String> {
    if STATE.with_borrow(|s| s.worker.is_some()) {
        return Ok(());
    }
    STATE.with_borrow_mut(|s| {
        s.late = Some(files_awaited(|| {
            lost("the rating worker was not fetched in time", None);
        }));
    });
    let parts = worker_parts().await;
    // Given up since: files that come later start nothing.
    if let Some(why) = STATE.with_borrow_mut(|s| {
        s.late = None;
        s.broken.clone()
    }) {
        return Err(why);
    }
    let (module, glue, wasm, boot) = parts?;
    let running = crate::web::wasm_worker::spawn(
        &boot,
        &glue,
        &wasm,
        &module,
        "the rating worker",
        heard,
        |event| {
            let detail = crate::web::wasm_worker::error_detail(event);
            let words = format!("the rating worker failed: {detail}");
            lost("the rating worker failed", Some(&words));
        },
    )?
    // This worker's alone: one ended idle and another started since
    // keeps its own time.
    .ready_within(READY_MS, || {
        lost("the rating worker did not start in time", None);
    });
    STATE.with_borrow_mut(|s| s.worker = Some(running));
    Ok(())
}

/// The worker is gone, or never came: what it had keeps its numbers, and
/// no more is rated this session (each song would wait for it again).
/// `why`: its kind, fixed English words, which one warning says; `words`,
/// where the browser or the worker said more, for the debug state alone
/// (they may hold an address).
fn lost(why: &'static str, words: Option<&str>) {
    let first = STATE.with_borrow_mut(|s| {
        let first = s.broken.is_none();
        s.broken.get_or_insert_with(|| words.unwrap_or(why).into());
        first
    });
    if first {
        ddi_log::warn!(
            target: "ddi::ratings",
            reason = why,
            "chart ratings stopped for the session: songs keep their own numbers"
        );
    }
    end_worker();
}

/// The song of `id`, `job`'s, was not read in time: the next song's turn
/// comes ([`tick`]), and it is read again after the others, or keeps its
/// own numbers this session (`ratings::put_off`). The worker, which waited
/// idle, stays.
fn unread(id: u32, job: Job) {
    if take_busy(id).is_none() {
        return;
    }
    let again = ratings::put_off(job);
    ddi_log::warn!(
        target: "ddi::ratings",
        again,
        "a song was not read in time for its rating"
    );
}

/// The song sent had no answer in time: its worker is ended, stuck on it,
/// and it alone keeps its own numbers this session; the next song starts
/// a worker anew ([`tick`]).
fn unanswered() {
    ddi_log::warn!(
        target: "ddi::ratings",
        "the rating worker did not answer in time: a song keeps its own numbers"
    );
    end_worker();
}

/// Ends the worker, the song it had done with none rated.
fn end_worker() {
    let id = STATE.with_borrow_mut(|s| {
        s.worker = None;
        s.busy.as_ref().map(|(id, _)| *id)
    });
    if let Some(id) = id {
        finish(id, Vec::new());
    }
}

/// What the worker said.
fn heard(data: JsValue) {
    let get = |k: &str| Reflect::get(&data, &JsValue::from_str(k)).ok();
    if get("ready").is_some_and(|v| v.is_truthy()) {
        let lost_message = STATE.with_borrow_mut(|s| {
            let queued = s.queued.take();
            if queued.is_some() {
                s.late = Some(answer_awaited(unanswered));
            }
            s.worker
                .as_mut()
                .is_some_and(|w| !w.now_ready(queued.as_slice()))
        });
        if lost_message {
            lost("the rating worker took no song", None);
        }
        return;
    }
    if let Some(why) = get("failed").and_then(|f| f.as_string()) {
        lost("the rating worker could not start", Some(&why));
        return;
    }
    let Some(id) = get("id").and_then(|v| v.as_f64()).map(|v| v as u32) else {
        return;
    };
    if let Some(ms) = get("ms").and_then(|v| v.as_f64()) {
        STATE.with_borrow_mut(|s| {
            s.songs += 1;
            s.ms += ms;
        });
    }
    let entries = |k: &str| -> Vec<Array> {
        get(k)
            .filter(|r| r.is_object())
            .map(|r| Array::from(&r).iter().map(|e| Array::from(&e)).collect())
            .unwrap_or_default()
    };
    let mut rated: Vec<Rated> = entries("rated").iter().filter_map(rated_of).collect();
    // The estimates: the estimator's JSON read as the game keeps it.
    let estimated = entries("estimated");
    if let Some(ms) = get("estimateMs").and_then(|v| v.as_f64()) {
        STATE.with_borrow_mut(|s| {
            s.estimated += estimated.len() as u32;
            s.estimate_ms += ms;
        });
    }
    for e in &estimated {
        let (Some(index), Some(digest)) = (
            e.get(0).as_f64().map(|v| v as usize),
            e.get(1).as_string().and_then(|d| d.parse().ok()),
        ) else {
            continue;
        };
        let estimate = e
            .get(2)
            .as_string()
            .and_then(|json| ratings::ChartEstimate::from_rating_json(&json));
        match rated.iter_mut().find(|r| r.index == index) {
            Some(r) => {
                r.estimated = true;
                r.estimate = estimate;
            }
            None => rated.push(Rated {
                index,
                digest,
                estimated: true,
                estimate,
                ..Rated::default()
            }),
        }
    }
    finish(id, rated);
    // The next song at once (spaced out by the testing aid `msdslow`).
    if ratings::wanted()
        && crate::perf::msd_slow_ms() == 0
        && let Some(job) = ratings::next()
    {
        rate(job);
    }
}

/// `[index, digest, values]` as [`Rated`].
fn rated_of(e: &Array) -> Option<Rated> {
    let index = e.get(0).as_f64()? as usize;
    let digest = e.get(1).as_string()?.parse().ok()?;
    let values = e.get(2);
    let values = if values.is_null() {
        None
    } else {
        let a = Array::from(&values);
        let mut v = [0f32; 8];
        for (k, x) in v.iter_mut().enumerate() {
            *x = a.get(k as u32).as_f64()? as f32;
        }
        Some(v)
    };
    Some(Rated {
        index,
        digest,
        values,
        ..Rated::default()
    })
}

/// `ratings` in `window.__DDI_DEBUG`: whether an option wants ratings,
/// whether a play pauses them, the songs waiting, the song being rated,
/// the charts rated this session and known, and the worker's songs and
/// time (ms), and why it is broken if it is.
pub(crate) fn debug_into(obj: &Object) {
    let st = ratings::status();
    let o = Object::new();
    let set = |k: &str, v: JsValue| {
        let _ = Reflect::set(&o, &JsValue::from_str(k), &v);
    };
    set("wanted", st.wanted.into());
    set("paused", st.paused.into());
    set("pending", (st.pending as f64).into());
    set(
        "rating",
        st.rating.map_or(JsValue::NULL, |s| JsValue::from_str(&s)),
    );
    set("rated", (st.rated as f64).into());
    set("known", (st.known as f64).into());
    set("estimates", (st.estimates as f64).into());
    set(
        "source",
        JsValue::from_str(match ratings::source() {
            ratings::Source::Song => "song",
            ratings::Source::Msd => "msd",
            ratings::Source::Estimate => "estimate",
        }),
    );
    STATE.with_borrow(|s| {
        set("worker", s.worker.is_some().into());
        set("workerSongs", f64::from(s.songs).into());
        set("workerMs", s.ms.into());
        set("workerEstimated", f64::from(s.estimated).into());
        set("workerEstimateMs", s.estimate_ms.into());
        set(
            "broken",
            s.broken
                .clone()
                .map_or(JsValue::NULL, |b| JsValue::from_str(&b)),
        );
    });
    let _ = Reflect::set(obj, &JsValue::from_str("ratings"), &o);
}
