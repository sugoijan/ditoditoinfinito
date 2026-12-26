//! A play's presses corrected from the player's earlier plays (an
//! experiment, off by default: `ddi_ui::state::presses`, which works the
//! corrections out): each lane edge is judged as though it came its
//! kind's correction later, the same amount all through the play, in the
//! one place where an edge's host time goes on to become song time
//! ([`super::PlaySession`]'s tick, before `Player::input`).
//!
//! What is judged by time alone (a miss, a hold kept) moves with it: the
//! play is judged up to the frame's time corrected alike
//! ([`Presses::judged_to`]), so that an edge has the same room to arrive
//! late as in any play (`ddi_engine::player::JUDGE_LAG`). The clock, what
//! is drawn and the sound know nothing of it.
//!
//! That time goes by the kinds that pressed so far, so that with one kind
//! in play nothing waits. A kind that joins with a lesser correction may
//! so find the play judged past its first presses' corrected times: they
//! are judged late, at the time judged then
//! (`ddi_engine::player::Results::late_edges`), by
//!
//! - the corrections' difference less the time since the other kind's last
//!   edge (judged at its own time, ahead of the lag), or
//! - with none so near, the difference less the lag at most: nothing where
//!   the kinds are no further apart than that.
//!
//! So by less than twice `ddi_ui::state::presses::CAP`, 60 ms, and only
//! until the difference has passed since. No edge is lost or judged twice,
//! and the time judged to waits there, never going back.

use std::collections::VecDeque;

use ddi_engine::input::InputEvent;
use ddi_engine::judge::{JudgeEvent, JudgeEventKind};
use ddi_platform::{DeviceId, HostTime};
use ddi_ui::state::presses::{Corrections, KeptPress, PressKind};

use super::records::rounded;

pub(super) struct Presses {
    by: Corrections,
    /// The taps hit with each kind that pressed a lane, and the sum of
    /// their offsets.
    hits: [Option<(u32, f64)>; PressKind::ALL.len()],
    /// Each lane's press: its kind, which its release is corrected as, and
    /// the corrected time of the lane's last edge, which none after it
    /// goes before.
    lanes: Vec<(Option<PressKind>, f64)>,
    /// The least correction of the devices that pressed so far.
    least: Option<f64>,
    /// The latest time the play was judged to ([`Presses::judged_to`]).
    judged_to: f64,
    /// Edges not judged yet, in the order of their corrected times: the
    /// judge only moves forward, so with two kinds in play an edge moved
    /// later waits for what the other kind may still press before it.
    /// With one kind none waits past the frame it came in.
    waiting: VecDeque<(Option<PressKind>, InputEvent)>,
}

impl Presses {
    pub fn new(by: Corrections, lanes: usize) -> Presses {
        let in_ms = |kind| {
            let by = by.of(Some(kind));
            (by != 0.0).then(|| rounded(by * 1000.0, 10.0))
        };
        ddi_log::debug!(
            target: "ddi::play",
            keyboard_ms = in_ms(PressKind::Keyboard),
            pad_ms = in_ms(PressKind::Pad),
            touch_ms = in_ms(PressKind::Touch),
            "presses corrected from earlier plays"
        );
        Presses {
            by,
            hits: Default::default(),
            lanes: vec![(None, f64::NEG_INFINITY); lanes],
            least: None,
            judged_to: f64::NEG_INFINITY,
            waiting: VecDeque::new(),
        }
    }

    /// Takes the lane edge `ev` from `device`, to be judged when due.
    pub fn take(&mut self, mut ev: InputEvent, device: &DeviceId) {
        let Some(lane) = self.lanes.get_mut(usize::from(ev.lane)) else {
            return;
        };
        if ev.pressed {
            lane.0 = PressKind::of(device);
            let by = self.by.of(lane.0);
            self.least = Some(self.least.map_or(by, |l| l.min(by)));
            if let Some(kind) = lane.0 {
                self.hits[kind as usize].get_or_insert_default();
            }
        }
        let at = (ev.host_time.0 + self.by.of(lane.0)).max(lane.1);
        lane.1 = at;
        ev.host_time = HostTime(at);
        let place = self.waiting.partition_point(|(_, w)| w.host_time.0 <= at);
        self.waiting.insert(place, (lane.0, ev));
    }

    /// The time before which no edge still to come of the kinds that
    /// pressed so far is moved, at host second `now`.
    fn settled(&self, now: f64) -> f64 {
        now + self.least.unwrap_or_else(|| self.by.least())
    }

    /// Where the play is judged to at host second `now`: no edge still to
    /// come of the kinds that pressed so far is moved before it; one of a
    /// kind still to join may be (the module's doc says by how much).
    /// It never goes back: as a kind joins with a lesser correction it
    /// waits, so that a quit comes after every press judged.
    pub fn judged_to(&mut self, now: f64) -> f64 {
        self.judged_to = self.judged_to.max(self.settled(now));
        self.judged_to
    }

    /// The next edge due at host second `now`.
    pub fn due(&mut self, now: f64) -> Option<(Option<PressKind>, InputEvent)> {
        let to = self.settled(now);
        self.waiting.pop_front_if(|(_, w)| w.host_time.0 <= to)
    }

    /// `events` were judged from an edge of `kind`.
    pub fn judged(&mut self, kind: Option<PressKind>, events: &[JudgeEvent]) {
        let Some((hits, sum)) = kind.and_then(|k| self.hits[k as usize].as_mut()) else {
            return;
        };
        for e in events {
            if let JudgeEventKind::Tap(tier, delta) = e.kind
                && !tier.is_miss()
            {
                *hits += 1;
                *sum += delta;
            }
        }
    }

    /// What the play keeps of it: each kind that pressed a lane.
    pub fn kept(&self) -> Vec<KeptPress> {
        PressKind::ALL
            .into_iter()
            .filter_map(|kind| {
                let (hits, sum) = self.hits[kind as usize]?;
                Some(KeptPress {
                    kind,
                    by: self.by.of(Some(kind)),
                    hits,
                    mean: rounded(sum / f64::from(hits.max(1)), 1e6),
                })
            })
            .collect()
    }
}
