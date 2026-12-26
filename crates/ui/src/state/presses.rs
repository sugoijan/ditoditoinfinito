//! The press correction: how much later or earlier a play counts each
//! press, worked out from the player's earlier plays alone. An experiment
//! behind the experimental settings' `presses.correct`
//! ([`Settings::press_correction`]), off by default; every number and
//! name here is PROPOSED.
//!
//! - **By kind of device** ([`PressKind`]): the keyboard, controllers and
//!   the touch screen each have their own.
//! - **A play's center** for a kind: the mean offset of the taps hit with
//!   it, the correction that play had taken out again
//!   ([`KeptPress::center`]), so that a correction is never made from
//!   itself.
//! - **The correction** ([`correction`]): minus the weighted mean of the
//!   kind's centers, a play's weight halving every [`HALVES_EVERY`] plays,
//!   within [`CAP`] either way; none under [`FROM`] plays.
//! - **Under the visual offset in force** ([`center_now`]): the player
//!   follows the arrows, so a center is true for the visual offset its
//!   play was drawn under and is moved to the one the next play has.
//! - **The sound's offset is left out on purpose**, and so is the sound
//!   output: plays under any of them are pooled. The arrows are drawn by
//!   the clock the presses are judged on, so a sound offset moves both
//!   alike, and over the kept plays studied a play's center hardly moved
//!   with it. Moving the centers by it would correct presses for a sound
//!   the player did not follow.
//!
//! It is added to the time a press is judged at (`ddi_session`'s
//! `play/presses.rs`), never to what is drawn, to the sound, or to a
//! device's stored offsets. The cap is there because a player may follow
//! the correction, which then grows.
//!
//! Nothing of it is stored but in the plays themselves
//! ([`PlayRecord::presses`](super::history::PlayRecord::presses)): the
//! centers are read from the newest kept plays and remembered in memory
//! ([`Centers`]).

use std::cell::RefCell;
use std::collections::HashMap;

use ddi_platform::DeviceId;
use serde::{Deserialize, Serialize};

use super::history::{History, InputDevice, PlayEntry, PlayRecord, PlaySummary, Worked};
#[cfg(doc)]
use super::settings::Settings;

/// A play's weight halves with every this many newer ones (PROPOSED).
pub const HALVES_EVERY: f64 = 10.0;

/// The most a press is moved either way, seconds (PROPOSED).
pub const CAP: f64 = 0.030;

/// The fewest plays of a kind a correction is made from (PROPOSED): one
/// play's center strays a good deal from the next one's.
pub const FROM: usize = 5;

/// The fewest taps hit with a kind for a play's center to count
/// (PROPOSED; [`super::history::timing::MIN_HITS_PER_PLAY`]'s number).
pub const TAPS: u32 = super::history::timing::MIN_HITS_PER_PLAY;

/// The newest plays looked at, of every kind together (PROPOSED): the
/// next one back would weigh a thousandth of the newest.
pub const LAST: usize = 100;

/// A kind of input device.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PressKind {
    Keyboard,
    /// Controllers, dance pads among them, whatever their model.
    Pad,
    Touch,
}

impl PressKind {
    pub const ALL: [PressKind; 3] = [PressKind::Keyboard, PressKind::Pad, PressKind::Touch];

    /// The kind of the device a press came from (`None`: no kind the
    /// correction knows, whose presses are left as they are).
    pub fn of(device: &DeviceId) -> Option<PressKind> {
        match device {
            DeviceId::Keyboard => Some(PressKind::Keyboard),
            DeviceId::Gamepad(_) => Some(PressKind::Pad),
            DeviceId::Touch => Some(PressKind::Touch),
            DeviceId::Other(_) => None,
        }
    }

    /// The kind of a device as a play kept it.
    fn of_kept(device: &InputDevice) -> Option<PressKind> {
        match device {
            InputDevice::Keyboard => Some(PressKind::Keyboard),
            InputDevice::Pad { .. } => Some(PressKind::Pad),
            InputDevice::Touch => Some(PressKind::Touch),
            InputDevice::Other { .. } => None,
        }
    }

    /// Its name, as stored and as the results' message selects it.
    pub fn name(self) -> &'static str {
        match self {
            PressKind::Keyboard => "keyboard",
            PressKind::Pad => "pad",
            PressKind::Touch => "touch",
        }
    }
}

/// Each kind's correction for one play: seconds added to the time of a
/// press (positive: it counts as later), 0 for a kind with none.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Corrections([f64; PressKind::ALL.len()]);

impl Corrections {
    /// Each kind's, as `by` gives it.
    pub fn new(by: impl FnMut(PressKind) -> f64) -> Corrections {
        Corrections(PressKind::ALL.map(by))
    }

    /// What a press of `kind` is moved by.
    pub fn of(&self, kind: Option<PressKind>) -> f64 {
        kind.map_or(0.0, |k| self.0[k as usize])
    }

    /// The least of them, 0 at most.
    pub fn least(&self) -> f64 {
        self.0.iter().copied().fold(0.0, f64::min)
    }
}

/// How a kept play's presses of one kind were timed
/// ([`PlayRecord::presses`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct KeptPress {
    pub kind: PressKind,
    /// The correction the play had, seconds (0: none yet).
    pub by: f64,
    /// The taps hit with it.
    pub hits: u32,
    /// Their mean offset as judged, the correction in it, seconds.
    pub mean: f64,
}

impl KeptPress {
    /// Where the player's own presses sat: the correction taken out.
    fn center(&self) -> f64 {
        self.mean - self.by
    }
}

/// The correction a kind's plays' `centers`, the newest first, give.
pub fn correction(centers: &[f64]) -> f64 {
    if centers.len() < FROM {
        return 0.0;
    }
    let (mut sum, mut weights) = (0.0, 0.0);
    for (i, center) in centers.iter().enumerate() {
        let weight = 0.5f64.powf(i as f64 / HALVES_EVERY);
        sum += weight * center;
        weights += weight;
    }
    // To the microsecond, as the presses' times are kept.
    ((-sum / weights).clamp(-CAP, CAP) * 1e6).round() / 1e6
}

/// A play's `center` under the visual offset `then` as it would have been
/// under `now` (all seconds):
///
/// - the arrows are drawn at song time + visual offset
///   (`ddi_engine::clock::SongClock::render_time`), so a note at `n`
///   crosses the receptors at song time `n - visual`;
/// - a player who presses `lead` after that is judged at a center of
///   `lead - visual`;
/// - `lead` is theirs whatever the offset, so `center + then - now`.
///
/// This holds at a music rate of 1, which is every play's today: a play at
/// another rate would take the visual offset divided by the rate.
fn center_now(center: f64, then: f64, now: f64) -> f64 {
    center + (then - now)
}

/// Whether a play counts by its summary: a person's own, finished or
/// failed, unassisted, at 1x, with taps enough.
fn counts(s: &PlaySummary) -> bool {
    s.counts()
        && s.options.as_ref().is_some_and(|o| o.clock.rate == 1.0)
        && s.worked
            .as_ref()
            .is_some_and(|w| !w.assist && w.hits >= TAPS)
}

/// The newest [`LAST`] plays that count, the newest first.
fn newest(history: &History) -> Vec<(&String, &PlaySummary)> {
    let mut plays: Vec<_> = history.iter().filter(|(_, s)| counts(s)).collect();
    plays.sort_by(|a, b| b.1.time.total_cmp(&a.1.time).then(b.0.cmp(a.0)));
    plays.truncate(LAST);
    plays
}

/// A play's center for each kind it had taps enough of. A play that did
/// not keep its presses by kind (the switch was off) has one where it was
/// played with one kind alone.
fn centers(inputs: &[InputDevice], kept: &[KeptPress], worked: &Worked) -> Vec<(PressKind, f64)> {
    if kept.is_empty() {
        let mut kinds = inputs.iter().map(PressKind::of_kept);
        let Some(Some(kind)) = kinds.next() else {
            return Vec::new();
        };
        let alone = kinds.all(|k| k == Some(kind)) && worked.hits >= TAPS;
        return alone.then_some((kind, worked.mean)).into_iter().collect();
    }
    kept.iter()
        .filter(|k| k.hits >= TAPS)
        .map(|k| (k.kind, k.center()))
        .collect()
}

/// What the kept plays read so far say, by play: each kind's center (none:
/// the play tells nothing).
#[derive(Default)]
pub(super) struct Centers(RefCell<HashMap<String, Vec<(PressKind, f64)>>>);

impl Centers {
    /// Play `id`, just kept.
    pub(super) fn learn(&self, id: &str, record: &PlayRecord, summary: &PlaySummary) {
        if let Some(w) = &summary.worked {
            let centers = centers(&record.setup.inputs, &record.presses, w);
            self.0.borrow_mut().insert(id.to_owned(), centers);
        }
    }

    /// The plays of `history` the corrections want that are not read yet.
    pub(super) fn unread(&self, history: &History) -> Vec<String> {
        let read = self.0.borrow();
        newest(history)
            .into_iter()
            .filter(|(id, _)| !read.contains_key(*id))
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// Plays `ids` of `history` from their `entries` as stored: one that
    /// is gone or does not read tells nothing.
    pub(super) fn read(&self, ids: Vec<String>, entries: &[PlayEntry], history: &History) {
        /// What is read of a record (the rest left alone).
        #[derive(Default, Deserialize)]
        #[serde(default)]
        struct Pressed {
            setup: Setup,
            #[serde(deserialize_with = "ddi_engine::lenient")]
            presses: Vec<KeptPress>,
        }
        #[derive(Default, Deserialize)]
        #[serde(default)]
        struct Setup {
            #[serde(deserialize_with = "ddi_engine::lenient")]
            inputs: Vec<InputDevice>,
        }
        let mut read = self.0.borrow_mut();
        for id in ids {
            let pressed: Pressed = entries
                .iter()
                .find(|e| e.id == id)
                .and_then(|e| serde_json::from_str(&e.record).ok())
                .unwrap_or_default();
            let centers = history
                .get(&id)
                .and_then(|s| s.worked.as_ref())
                .map(|w| centers(&pressed.setup.inputs, &pressed.presses, w))
                .unwrap_or_default();
            read.insert(id, centers);
        }
    }

    /// The corrections `history`'s newest plays give a play drawn under
    /// `visual_offset` (seconds); none while one of them is still to be
    /// read.
    pub(super) fn corrections(&self, history: &History, visual_offset: f64) -> Corrections {
        let read = self.0.borrow();
        let mut by_kind: [Vec<f64>; PressKind::ALL.len()] = Default::default();
        for (id, summary) in newest(history) {
            let Some(centers) = read.get(id) else {
                return Corrections::default();
            };
            let then = summary
                .options
                .as_ref()
                .map_or(visual_offset, |o| o.clock.visual_offset);
            for &(kind, center) in centers {
                by_kind[kind as usize].push(center_now(center, then, visual_offset));
            }
        }
        Corrections::new(|kind| correction(&by_kind[kind as usize]))
    }
}

#[cfg(test)]
#[path = "presses_tests.rs"]
mod tests;
