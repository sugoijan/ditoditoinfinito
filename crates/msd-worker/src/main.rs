//! The web's chart rating worker (plan `msd-ratings`): an
//! imported song's simfile parsed as the library parses it (its generated
//! versions added, `ddi_chart`), the four-lane charts asked for rated
//! (`ddi_msd`) and the original Single charts asked for estimated
//! (`ddi_rating`, "The DDI estimate as a source"), off the page's thread. The page starts one only while a
//! chart ratings option wants ratings, sends it a song at a time and never
//! during a play (`crates/web/src/ratings.rs`).
//!
//! Protocol (the page's boot script loads this module from the compiled
//! `WebAssembly.Module` the page sends): the worker says `{ready: true}`
//! once it listens; the page sends `{id, text, ext, charts, estimates}` (the
//! simfile's text and extension, the places in the parsed song of the
//! charts to rate and of those to estimate); the worker answers `{id,
//! rated, estimated, ms, estimateMs}`, `rated` an array of `[index, digest,
//! values]` (the digest 32 hex digits, `values` the eight numbers or
//! `null`), `estimated` one of `[index, digest, estimate]` (`estimate` the
//! estimator's own JSON, which the page reads with
//! `ddi_library::manifest::ChartEstimate::from_rating_json`, or `null`), or
//! `{id, error}`. `ms` is the time it all took, `estimateMs` the
//! estimates'.
//!
//! A chart's expectation by part (round E5b, the announcer's experimental
//! remarks, `crates/web/src/expected.rs`): the page sends `{id, text,
//! ext, expect, bounds}` (`expect` the chart's place, `bounds` its parts'
//! times in µs, an array of numbers); the worker answers `{id, digest,
//! levels, ms}`, `levels` ten arrays of `points, most, trend_sd` three by
//! three (`ddi_rating::expected_parts`), or `{id, digest, outside, ms}`
//! with the estimator's words where the chart is outside its domain.
//!
//! The curves the player's level is made of (round MC, the same page's):
//! the page sends `{id, text, ext, place}` (`place` the digests of the
//! charts wanted); the worker answers `{id, placed, ms}`, `placed` an
//! array of `[digest, curve]` for each of them the simfile has (`curve`
//! ten numbers, `ddi_rating::curve`, or `null` where the chart is outside
//! the estimator's domain), or `{id, error, ms}`.

#[cfg(target_arch = "wasm32")]
fn main() {
    use js_sys::{Array, Object, Reflect};
    use wasm_bindgen::JsCast;
    use wasm_bindgen::prelude::*;
    use web_sys::{DedicatedWorkerGlobalScope, MessageEvent};

    let scope: DedicatedWorkerGlobalScope = js_sys::global().unchecked_into();
    let set = |o: &Object, k: &str, v: &JsValue| {
        let _ = Reflect::set(o, &JsValue::from_str(k), v);
    };
    let reply = scope.clone();
    let on_message = Closure::<dyn FnMut(MessageEvent)>::new(move |event: MessageEvent| {
        let data = event.data();
        let get = |k: &str| Reflect::get(&data, &JsValue::from_str(k)).ok();
        let id = get("id").unwrap_or(JsValue::UNDEFINED);
        let text = get("text").and_then(|t| t.as_string()).unwrap_or_default();
        let ext = get("ext").and_then(|t| t.as_string()).unwrap_or_default();
        let places = |k: &str| -> Vec<usize> {
            get(k)
                .filter(|c| c.is_object())
                .map(|c| Array::from(&c))
                .map(|a| a.iter().filter_map(|v| v.as_f64()).map(|v| v as usize).collect())
                .unwrap_or_default()
        };
        // A chart's expectation by part (round E5b).
        if let Some(index) = get("expect").and_then(|v| v.as_f64()) {
            let bounds: Vec<i64> = get("bounds")
                .filter(|c| c.is_object())
                .map(|c| Array::from(&c))
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_f64())
                        .map(|v| v as i64)
                        .collect()
                })
                .unwrap_or_default();
            let began = js_sys::Date::now();
            let msg = Object::new();
            set(&msg, "id", &id);
            match ddi_chart::formats::sm::parse_simfile(&text, &ext.to_ascii_lowercase()) {
                Ok(song) => {
                    let index = index as usize;
                    if index < song.charts.len() {
                        let digest = song.chart_digest(index).to_string();
                        set(&msg, "digest", &JsValue::from_str(&digest));
                    }
                    match ddi_rating::expected_parts(&song, index, &bounds) {
                        Ok(e) => {
                            let levels = Array::new();
                            for level in &e.levels {
                                let flat = Array::new();
                                for p in level {
                                    flat.push(&JsValue::from(p.points));
                                    flat.push(&JsValue::from(p.most));
                                    flat.push(&JsValue::from(p.trend_sd));
                                }
                                levels.push(&flat);
                            }
                            set(&msg, "levels", &levels);
                        }
                        Err(why) => set(&msg, "outside", &JsValue::from_str(&why)),
                    }
                }
                Err(e) => set(&msg, "error", &JsValue::from_str(&e.to_string())),
            }
            set(&msg, "ms", &JsValue::from(js_sys::Date::now() - began));
            let _ = reply.post_message(&msg);
            return;
        }
        // A song's curves for the player's level (round MC).
        if let Some(wanted) = get("place").filter(|v| v.is_object()) {
            let wanted: Vec<String> = Array::from(&wanted)
                .iter()
                .filter_map(|v| v.as_string())
                .collect();
            let began = js_sys::Date::now();
            let msg = Object::new();
            set(&msg, "id", &id);
            match ddi_chart::formats::sm::parse_simfile(&text, &ext.to_ascii_lowercase()) {
                Ok(song) => {
                    let placed = Array::new();
                    for index in 0..song.charts.len() {
                        let digest = song.chart_digest(index).to_string();
                        if !wanted.contains(&digest) {
                            continue;
                        }
                        let curve = match ddi_rating::curve(&song, index) {
                            Ok(c) => c
                                .iter()
                                .map(|v| JsValue::from(*v))
                                .collect::<Array>()
                                .into(),
                            Err(_) => JsValue::NULL,
                        };
                        placed.push(&Array::of2(&JsValue::from_str(&digest), &curve));
                    }
                    set(&msg, "placed", &placed);
                }
                Err(e) => set(&msg, "error", &JsValue::from_str(&e.to_string())),
            }
            set(&msg, "ms", &JsValue::from(js_sys::Date::now() - began));
            let _ = reply.post_message(&msg);
            return;
        }
        let charts = places("charts");
        let estimates = places("estimates");
        let began = js_sys::Date::now();
        let msg = Object::new();
        set(&msg, "id", &id);
        match ddi_chart::formats::sm::parse_simfile(&text, &ext.to_ascii_lowercase()) {
            Ok(mut song) => {
                song.add_chart_versions();
                let rated = Array::new();
                for index in charts {
                    let Some(chart) = song.charts.get(index) else {
                        continue;
                    };
                    let entry = Array::new();
                    entry.push(&JsValue::from(index as f64));
                    entry.push(&JsValue::from_str(&song.chart_digest(index).to_string()));
                    match ddi_msd::chart::chart_msd(&song, chart) {
                        Some(v) => {
                            let values = Array::new();
                            for x in v {
                                values.push(&JsValue::from(f64::from(x)));
                            }
                            entry.push(&values);
                        }
                        None => {
                            entry.push(&JsValue::NULL);
                        }
                    }
                    rated.push(&entry);
                }
                set(&msg, "rated", &rated);
                let estimated = Array::new();
                let began = js_sys::Date::now();
                for index in estimates {
                    if index >= song.charts.len() {
                        continue;
                    }
                    let entry = Array::new();
                    entry.push(&JsValue::from(index as f64));
                    entry.push(&JsValue::from_str(&song.chart_digest(index).to_string()));
                    match ddi_rating::estimate_for_song_select(&song, index)
                        .ok()
                        .and_then(|e| serde_json::to_string(&e).ok())
                    {
                        Some(json) => entry.push(&JsValue::from_str(&json)),
                        None => entry.push(&JsValue::NULL),
                    };
                    estimated.push(&entry);
                }
                set(&msg, "estimated", &estimated);
                set(&msg, "estimateMs", &JsValue::from(js_sys::Date::now() - began));
            }
            Err(e) => set(&msg, "error", &JsValue::from_str(&e.to_string())),
        }
        set(&msg, "ms", &JsValue::from(js_sys::Date::now() - began));
        let _ = reply.post_message(&msg);
    });
    scope.set_onmessage(Some(on_message.as_ref().unchecked_ref()));
    on_message.forget();
    let ready = Object::new();
    set(&ready, "ready", &JsValue::TRUE);
    let _ = scope.post_message(&ready);
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {}
