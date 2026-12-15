//! The announcer director's study: packs read as the game reads them,
//! scripted scenarios made into moments, the director
//! (`ddi_voice_director`) run on them; JSON in and out.
//!
//! A DEVELOPMENT TOOL, never shipped. Its scenarios are scripted
//! happenings, not plays: making moments from a real play (the hidden
//! evaluation, trouble spots, the player model) is a later step of the
//! build order (plan `announcer-revamp`). [`study`] is the thin
//! piece that turns happenings into moments; the decisions are the
//! director's alone, and a pack is read by the library's own code
//! ([`packs`]).

pub mod explain;
#[cfg(not(target_arch = "wasm32"))]
pub mod files;
pub mod packs;
pub mod reveal;
pub mod sheets;
pub mod study;

use ddi_voice_director::{Moment, Pack, Rules, Run};
use serde::{Deserialize, Serialize};
use study::Scenario;

/// What the page sends to run a scenario.
#[derive(Deserialize)]
pub struct Input {
    /// The rules; the draft's defaults where missing.
    #[serde(default)]
    pub rules: Option<Rules>,
    pub pack: Pack,
    pub scenario: Scenario,
}

/// What the page gets back.
#[derive(Serialize)]
pub struct Output {
    /// The lines the scenario assumed the pack has, added to it.
    pub assumed: Vec<String>,
    pub moments: Vec<Moment>,
    /// The play's phase from each time on.
    pub phases: Vec<study::PhaseAt>,
    /// Each results opening's reveal (round AV4), by its happening.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub reveals: Vec<(usize, reveal::Shown)>,
    /// The life gauge as the comeback's rule read it (O12), where the
    /// scenario has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gauge: Option<study::GaugeView>,
    pub run: Run,
}

fn json<T: Serialize>(value: &T) -> String {
    serde_json::to_string(value).unwrap_or_else(|e| error(&e.to_string()))
}

fn error(e: &str) -> String {
    serde_json::json!({ "error": e }).to_string()
}

/// Runs a scenario: the page's call, and the golden tests'.
pub fn run_json(input: &str) -> String {
    match serde_json::from_str::<Input>(input) {
        Ok(i) => {
            let rules = match study::with_sets(&i.scenario, &i.rules.unwrap_or_default()) {
                Ok(r) => r,
                Err(e) => return error(&e),
            };
            let moments = study::moments(&i.scenario, &rules);
            let (pack, assumed) = study::with_assumed(&i.scenario, &i.pack);
            let run = ddi_voice_director::run(&rules, &pack, i.scenario.place, &moments);
            let reveals = i
                .scenario
                .happenings
                .iter()
                .enumerate()
                .filter_map(|(n, h)| study::revealed(h).map(|r| (n, r)))
                .collect();
            json(&Output {
                assumed,
                gauge: study::gauge(&i.scenario, &rules),
                phases: study::phases(&i.scenario),
                reveals,
                moments,
                run,
            })
        }
        Err(e) => error(&e.to_string()),
    }
}

/// The draft's rules, every type of play's phases and branches, and every
/// line with its fallbacks.
pub fn defaults_json() -> String {
    #[derive(Serialize)]
    struct Defaults {
        rules: Rules,
        plays: Vec<ddi_voice_director::PlayType>,
        lines: Vec<packs::LineInfo>,
        min_fade: f64,
    }
    json(&Defaults {
        rules: Rules::default(),
        plays: ddi_voice_director::plays(),
        lines: packs::lines(),
        min_fade: ddi_voice_director::MIN_FADE,
    })
}

/// What the page sends for the sheets: the rules (the draft's where
/// missing).
#[derive(Deserialize, Default)]
pub struct SheetsInput {
    #[serde(default)]
    pub rules: Option<Rules>,
}

/// Every line's sheet, the rules in sentences and the open choices,
/// under the rules given.
pub fn sheets_json(input: &str) -> String {
    #[derive(Serialize)]
    struct Out {
        sheets: Vec<sheets::Sheet>,
        sentences: Vec<explain::Paragraph>,
        choices: Vec<explain::Choice>,
    }
    let i = if input.trim().is_empty() {
        SheetsInput::default()
    } else {
        match serde_json::from_str::<SheetsInput>(input) {
            Ok(i) => i,
            Err(e) => return error(&e.to_string()),
        }
    };
    let rules = i.rules.unwrap_or_default();
    json(&Out {
        sheets: sheets::sheets(&rules, &packs::lines()),
        sentences: explain::sentences(&rules),
        choices: explain::choices(),
    })
}

/// Reads the announcers among a folder's or a zip's files.
pub fn scan_json(input: &str) -> String {
    match serde_json::from_str::<packs::ScanInput>(input) {
        Ok(i) => json(&packs::scan(&i)),
        Err(e) => error(&e.to_string()),
    }
}

/// A director's pack from a scanned pack's lines and their lengths.
pub fn pack_json(input: &str) -> String {
    match serde_json::from_str::<packs::PackInput>(input) {
        Ok(i) => json(&packs::make(&i)),
        Err(e) => error(&e.to_string()),
    }
}

/// The exports the page calls: plain functions over the module's memory
/// (no bindings generated). The page writes its JSON at `study_alloc`'s
/// pointer, calls one of the calls, and reads the answer's length of
/// bytes at `study_out`. A sound's samples go at `study_alloc_f32`'s
/// pointer, its channels one after another, for `study_voiced`.
#[cfg(target_arch = "wasm32")]
mod exports {
    use std::cell::RefCell;

    thread_local! {
        static IN: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
        static OUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
        static SAMPLES: RefCell<Vec<f32>> = const { RefCell::new(Vec::new()) };
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn study_alloc(len: usize) -> *mut u8 {
        IN.with(|b| {
            let mut b = b.borrow_mut();
            b.clear();
            b.resize(len, 0);
            b.as_mut_ptr()
        })
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn study_alloc_f32(len: usize) -> *mut f32 {
        SAMPLES.with(|b| {
            let mut b = b.borrow_mut();
            b.clear();
            b.resize(len, 0.0);
            b.as_mut_ptr()
        })
    }

    fn call(f: fn(&str) -> String) -> usize {
        let input = IN.with(|b| String::from_utf8_lossy(&b.borrow()).into_owned());
        let out = f(&input);
        OUT.with(|o| {
            *o.borrow_mut() = out.into_bytes();
            o.borrow().len()
        })
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn study_run() -> usize {
        call(super::run_json)
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn study_defaults() -> usize {
        call(|_| super::defaults_json())
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn study_sheets() -> usize {
        call(crate::sheets_json)
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn study_scan() -> usize {
        call(super::scan_json)
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn study_pack() -> usize {
        call(super::pack_json)
    }

    /// The voiced length of the sound at `study_alloc_f32`'s pointer:
    /// `channels` channels of `frames` samples each, at `rate`.
    #[unsafe(no_mangle)]
    pub extern "C" fn study_voiced(frames: usize, channels: usize, rate: u32) -> f64 {
        SAMPLES.with(|s| {
            let s = s.borrow();
            let chans: Vec<&[f32]> = (0..channels)
                .map(|c| s.get(c * frames..(c + 1) * frames).unwrap_or(&[]))
                .collect();
            super::packs::voiced(&chans, rate).1
        })
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn study_out() -> *const u8 {
        OUT.with(|o| o.borrow().as_ptr())
    }
}
