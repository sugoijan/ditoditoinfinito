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
//! chart's reading, and a play reads what is there as it begins.

use std::cell::RefCell;
use std::collections::HashMap;

use ddi_chart::{ChartDigest, Song};
use ddi_ui::state::expected::{self, Levels, Missing, PartPoints};
use js_sys::{Array, Object, Reflect};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_sys::{Event, MessageEvent, Worker};

use crate::web::js_err;

/// How long the worker stays once nothing waits, ms.
const IDLE_MS: u32 = 10_000;

/// How long the worker may take to say it is ready, ms.
const READY_MS: u32 = 25_000;

struct Running {
    worker: Worker,
    /// Which start this worker is ([`State::started`]): a start's timer
    /// fails its own worker alone, never one started after it.
    generation: u32,
    ready: bool,
    _on_message: Closure<dyn FnMut(MessageEvent)>,
    _on_error: Closure<dyn FnMut(Event)>,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.worker.set_onmessage(None);
        self.worker.set_onerror(None);
        self.worker.terminate();
    }
}

#[derive(Default)]
struct State {
    worker: Option<Running>,
    starting: bool,
    /// Sent or waiting to be: each chart's digest by its message's id.
    asked: HashMap<u32, ChartDigest>,
    queued: Vec<Object>,
    next: u32,
    /// Workers started this session.
    started: u32,
    /// Charts made, and the worker's time making them, ms.
    made: u32,
    ms: f64,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
}

/// Chart `chart` of `song` is to be read by part (`expected::ask` said
/// so): written and sent to the worker.
pub(crate) fn make(song: &Song, chart: usize) {
    let digest = song.chart_digest(chart);
    let bounds = expected::bounds(song, chart);
    let (text, written) = ddi_ui::state::ratings::rating_simfile(song, &[chart]);
    if written.first().map(|w| w.1) != Some(digest) {
        expected::put(
            digest,
            Err(Missing::Failed("the chart was not written".into())),
        );
        return;
    }
    let msg = Object::new();
    let set = |k: &str, v: &JsValue| {
        let _ = Reflect::set(&msg, &JsValue::from_str(k), v);
    };
    let id = STATE.with_borrow_mut(|s| {
        s.next = s.next.wrapping_add(1);
        s.asked.insert(s.next, digest);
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
        Some(w) if w.ready => w.worker.post_message(&msg).is_ok(),
        _ => {
            s.queued.push(msg);
            true
        }
    });
    if !posted {
        lost("the rating worker took no chart");
        return;
    }
    if STATE.with_borrow(|s| s.worker.is_none() && !s.starting) {
        STATE.with_borrow_mut(|s| s.starting = true);
        wasm_bindgen_futures::spawn_local(async {
            let started = start().await;
            STATE.with_borrow_mut(|s| s.starting = false);
            if let Err(e) = started {
                lost(&e);
            }
        });
    }
}

async fn start() -> Result<(), String> {
    let (module, glue, wasm, boot) = crate::ratings::worker_parts().await?;
    let worker = Worker::new(&boot).map_err(|e| js_err("starting the rating worker", e))?;
    let on_message = Closure::<dyn FnMut(MessageEvent)>::new(|event: MessageEvent| {
        heard(event.data());
    });
    let on_error = Closure::<dyn FnMut(Event)>::new(|event: Event| {
        event.prevent_default();
        let detail = crate::web::wasm_worker::error_detail(&event);
        lost(&format!("the rating worker failed: {detail}"));
    });
    worker.set_onmessage(Some(on_message.as_ref().unchecked_ref()));
    worker.set_onerror(Some(on_error.as_ref().unchecked_ref()));
    crate::web::wasm_worker::post_start(&worker, &glue, &wasm, &module)
        .map_err(|e| js_err("starting the rating worker", e))?;
    let generation = STATE.with_borrow_mut(|s| {
        s.started = s.started.wrapping_add(1);
        s.worker = Some(Running {
            worker,
            generation: s.started,
            ready: false,
            _on_message: on_message,
            _on_error: on_error,
        });
        s.started
    });
    // This worker's, if it is still the one running and not ready: one
    // ended idle and another started since keeps its own time (review 8).
    gloo::timers::callback::Timeout::new(READY_MS, move || {
        let late = STATE.with_borrow(|s| {
            s.worker
                .as_ref()
                .is_some_and(|w| w.generation == generation && !w.ready)
        });
        if late {
            lost("the rating worker did not start in time");
        }
    })
    .forget();
    Ok(())
}

/// The worker is gone, or never came: what it was asked failed (asked
/// again with the next play's chart).
fn lost(why: &str) {
    let asked: Vec<ChartDigest> = STATE.with_borrow_mut(|s| {
        s.worker = None;
        s.queued.clear();
        s.asked.drain().map(|(_, d)| d).collect()
    });
    for d in asked {
        expected::put(d, Err(Missing::Failed(why.to_string())));
    }
}

/// Ends the worker where nothing has been asked since.
fn idle_later() {
    gloo::timers::callback::Timeout::new(IDLE_MS, || {
        STATE.with_borrow_mut(|s| {
            if s.asked.is_empty() && !s.starting {
                s.worker = None;
            }
        });
    })
    .forget();
}

/// What the worker said.
fn heard(data: JsValue) {
    let get = |k: &str| Reflect::get(&data, &JsValue::from_str(k)).ok();
    if get("ready").is_some_and(|v| v.is_truthy()) {
        let failed = STATE.with_borrow_mut(|s| {
            let queued = std::mem::take(&mut s.queued);
            match &mut s.worker {
                Some(w) => {
                    w.ready = true;
                    !queued.iter().all(|m| w.worker.post_message(m).is_ok())
                }
                None => false,
            }
        });
        if failed {
            lost("the rating worker took no chart");
        }
        return;
    }
    if let Some(why) = get("failed").and_then(|f| f.as_string()) {
        lost(&why);
        return;
    }
    let Some(id) = get("id").and_then(|v| v.as_f64()).map(|v| v as u32) else {
        return;
    };
    let Some(digest) = STATE.with_borrow_mut(|s| s.asked.remove(&id)) else {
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
    let made = if read != Some(digest) {
        Err(Missing::Failed("the chart read back is another".into()))
    } else if let Some(why) = get("outside").and_then(|v| v.as_string()) {
        Err(Missing::Outside(why))
    } else if let Some(levels) = get("levels")
        .filter(|v| v.is_object())
        .and_then(|v| levels_of(&Array::from(&v)))
    {
        Ok(levels)
    } else {
        Err(Missing::Failed(
            get("error").and_then(|v| v.as_string()).map_or_else(
                || "the worker's answer did not read".into(),
                |e| format!("the chart did not read: {e}"),
            ),
        ))
    };
    expected::put(digest, made);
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
