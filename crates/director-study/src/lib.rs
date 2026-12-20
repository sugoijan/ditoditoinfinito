//! The announcer director's study: packs read as the game reads them,
//! scripted scenarios made into moments, the director
//! (`ddi_voice_director`) run on them; JSON in and out, for the golden
//! traces (`tests/golden.rs`). Its browser page, and what only the page
//! used (its wasm exports and calls), are kept by the maintainers.
//!
//! A DEVELOPMENT TOOL, never shipped. Its scenarios are scripted
//! happenings, not plays: making moments from a real play (the hidden
//! evaluation, trouble spots, the player model) is a later step of the
//! build order (plan `announcer-revamp`). [`study`] is the thin
//! piece that turns happenings into moments; the decisions are the
//! director's alone, and a pack is read by the library's own code
//! ([`packs`]).

#[cfg(not(target_arch = "wasm32"))]
pub mod expect;
pub mod heard;
pub mod packs;
pub mod reveal;
pub mod study;

use ddi_voice_director::{Moment, Pack, Rules, Run};
use serde::{Deserialize, Serialize};
use study::Scenario;

/// A scenario to run, with its pack and rules.
#[derive(Deserialize)]
pub struct Input {
    /// The rules; the draft's defaults where missing.
    #[serde(default)]
    pub rules: Option<Rules>,
    pub pack: Pack,
    pub scenario: Scenario,
}

/// What a run gives back.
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

/// Runs a scenario: the golden tests' call.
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
