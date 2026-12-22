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

use std::cell::RefCell;
use std::collections::HashMap;

use ddi_chart::{ChartDigest, Song};
use ddi_ui::state::expected::{self, Levels, Missing, PartPoints};
use gloo::timers::callback::Timeout;
use js_sys::{Array, Object, Reflect};
use wasm_bindgen::prelude::*;

use crate::web::wasm_worker::Running;

/// How long the worker stays once nothing waits, ms.
const IDLE_MS: u32 = 10_000;

/// How long the worker may take to say it is ready, ms.
const READY_MS: u32 = 25_000;

/// How long the worker's files may take to be fetched and compiled, ms
/// (0.6 MB, on a slow connection).
const FETCH_MS: u32 = 60_000;

/// How long a chart sent may wait for its answer, ms: past it the worker
/// is taken for lost. No less than 30 s, nor than twenty times the
/// longest measured: 0.11 s from sent to answered over every bundled
/// Single chart (headless Chrome on a Mac), 0.08 s of it the worker's,
/// on the one with the most notes (831). Twice the 30 s, for a device
/// far slower and an imported chart far longer: a wait too short fails a
/// chart that would have come and asks for it again at every prompt,
/// one too long costs nothing a play waits for.
const ANSWER_MS: u32 = 60_000;

/// A chart asked of the worker.
struct Asked {
    digest: ChartDigest,
    /// Its answer's timer ([`ANSWER_MS`]), from when it was sent: none
    /// while it waits for the worker to be ready, which has times of its
    /// own ([`FETCH_MS`], [`READY_MS`]).
    late: Option<Timeout>,
}

/// The worker's files being fetched.
struct Start {
    /// Its number, so that files that come once it was given up start
    /// nothing.
    n: u32,
    /// Its timer ([`FETCH_MS`]), kept here so it goes with it.
    _late: Timeout,
}

#[derive(Default)]
struct State {
    /// The worker running, its start's timer with it
    /// (`Running::ready_within`).
    worker: Option<Running>,
    starting: Option<Start>,
    /// Sent or waiting to be, by its message's id.
    asked: HashMap<u32, Asked>,
    queued: Vec<Object>,
    next: u32,
    /// Charts made, and the worker's time making them, ms.
    made: u32,
    ms: f64,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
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
    let id = STATE.with_borrow_mut(|s| {
        s.next = s.next.wrapping_add(1);
        s.asked.insert(s.next, Asked { digest, late: None });
        s.next
    });
    set("id", &JsValue::from(id));
    set("text", &JsValue::from_str(&text));
    set("ext", &JsValue::from_str("ssc"));
    set("expect", &JsValue::from(0.0));
    let b = Array::new();
    for at in bounds {
        b.push(&JsValue::from(at as f64));
    }
    set("bounds", &b);
    let posted = STATE.with_borrow_mut(|s| match &s.worker {
        Some(w) if w.ready => {
            let sent = w.worker.post_message(&msg).is_ok();
            if let Some(asked) = s.asked.get_mut(&id) {
                asked.late = Some(answer_awaited());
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

/// The timer of a chart sent now.
fn answer_awaited() -> Timeout {
    Timeout::new(ANSWER_MS, || {
        lost("the rating worker did not answer in time");
    })
}

/// Fetches the worker's files, then starts it.
fn start() {
    let n = STATE.with_borrow_mut(|s| {
        s.next = s.next.wrapping_add(1);
        s.starting = Some(Start {
            n: s.next,
            _late: Timeout::new(FETCH_MS, || {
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
    let asked: Vec<ChartDigest> = STATE.with_borrow_mut(|s| {
        s.worker = None;
        s.starting = None;
        s.queued.clear();
        s.asked.drain().map(|(_, asked)| asked.digest).collect()
    });
    failed(&asked, why);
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

/// Ends the worker where nothing has been asked since.
fn idle_later() {
    Timeout::new(IDLE_MS, || {
        STATE.with_borrow_mut(|s| {
            if s.asked.is_empty() && s.starting.is_none() {
                s.worker = None;
            }
        });
    })
    .forget();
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
                asked.late = Some(answer_awaited());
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
    let Some(Asked { digest, .. }) = STATE.with_borrow_mut(|s| s.asked.remove(&id)) else {
        return;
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
    if STATE.with_borrow(|s| s.asked.is_empty()) {
        idle_later();
    }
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
    let _ = Reflect::set(obj, &JsValue::from_str("expected"), &o);
}
