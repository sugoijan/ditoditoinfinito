//! A battle stage's marks (plan `announcer-revamp`, section 2.23; the
//! first set decided 2026-12-20, its names working names, built in round
//! MK2): feats of the player's own, read at their play's end from what
//! their own device knows then, said by the announcer in place of
//! `gameplay cleared` where no lamp above a plain Clear is told (the
//! highest earned alone, `ddi_library::announcer::BattleMark`'s order).
//! The stage's results show the player's own beside their row, on their
//! device alone (round A1, `crate::battle::StageOutcome::marks`); nothing
//! is sent to the room, and nothing is kept.
//!
//! Each rule is a pure function of [`Facts`]; [`super::Battle::mark_facts`]
//! gathers those, in practice and online alike, and
//! [`super::Battle::marks_now`] is the way to a play's marks. What each
//! reads:
//!
//! - Knockout: an attack the player sent was still active on its
//!   recipient when that recipient went out. Active as the ledger has it
//!   (`ddi_room::attacks::AttackState::Active`): from its checkpoint (when
//!   it was committed) until its last shock's window has passed (its
//!   `clear_us`), both ends included. Out: the recipient's gauge first
//!   emptied (out of the battle; under Play on, failed and playing on),
//!   on its own judged song clock; a forfeit or a dropped connection is no
//!   knockout. In practice every CPU is judged on this device: exact.
//!   Online the attacks are the room's ledger as its news has reached the
//!   device, a person's going out their live stream's end (or its failed
//!   moment under Play on), a CPU the room computes here its own play.
//!   Where the stream has not said the recipient went out by the play's
//!   end (behind, or still in), that attack gives no knockout: the mark
//!   is never guessed. In a stage of two the win's line says the
//!   knockout too, so it is read once for both
//!   (`super::Battle::say_win`, [`Facts::knockout`]).
//! - Climbed back (Charts: Adaptive): a step down, a step up after it,
//!   and the chart the play ends on standing at or above the one it
//!   started on (the stage's ladder's heights, `Battle::rung_height`).
//!   The player's own steps: exact.
//! - Every shock dodged: the player's own battle shocks
//!   (`ddi_engine::battle::HazardJudge`): none stepped on, at least one
//!   avoided, none still pending. Exact.
//! - Never in trouble: the player's life never under
//!   [`NEVER_IN_TROUBLE_LIFE`] over the whole play, in a stage where at
//!   least one attack's shocks reached their field (went into their play),
//!   and no shock that may still land ([`may_land`]).
//!
//! The facts are read once, at the stage's end moment: every note judged,
//! the last one ended and no battle shock left that may still be stepped
//! on before the play finishes ([`may_land`]), up to a second after the
//! last note (`ddi_engine::player::END_MARGIN`), at the latest as the play
//! finishes. So the lamp told there and the marks are those the play ends
//! with. A shock whose window opens after the play's own end never lands:
//! it is not waited for, and blocks every shock dodged alone. A knockout
//! whose recipient goes out after the end moment is not read: the mark is
//! not given (never guessed).

use ddi_library::announcer::BattleMark;

/// Never in trouble's line (proposed, round MK2): the share of the gauge
/// the player's life never went under.
pub const NEVER_IN_TROUBLE_LIFE: f32 = 0.5;

/// An attack the player sent, as their device has it at their play's end
/// (song microseconds).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sent {
    /// Its checkpoint's time: when it was committed.
    pub committed_us: i64,
    /// When its last shock's window has passed: over.
    pub clear_us: i64,
    /// When its recipient went out (their gauge first emptied, on their
    /// own judged clock), where the device knows they did.
    pub out_us: Option<i64>,
}

/// The player's steps under "Charts: Adaptive": the height among the
/// stage's charts of the one they started on (0 the stage's, negative
/// easier, positive harder), and each step in order, up or down, with
/// the height of the chart it went to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Climb {
    pub start: i32,
    pub steps: Vec<(bool, i32)>,
}

/// The player's battle shocks, as judged at their play's end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shocks {
    pub hit: u32,
    pub avoided: u32,
    /// Neither yet: still to come or inside their window.
    pub pending: u32,
    /// Of those pending, the ones that may still be stepped on
    /// ([`may_land`]).
    pub due: u32,
}

impl Shocks {
    /// Every shock put into the play: an attack reached the field.
    pub fn total(self) -> u32 {
        self.hit + self.avoided + self.pending
    }
}

/// How many battle shocks of the play `human` may still be stepped on:
/// neither stepped on nor avoided, their window opening before the play's
/// own end (`ddi_engine::Player::end_time`: its last note's end and a
/// second), while it has not finished. None outside a battle.
pub fn may_land(human: &ddi_engine::Player) -> u32 {
    use ddi_engine::battle::HazardState;
    let Some(h) = human.hazards().filter(|_| !human.finished()) else {
        return 0;
    };
    let end = human.end_time() + h.window();
    h.mines()
        .iter()
        .filter(|m| m.state == HazardState::Pending && m.seconds < end)
        .count() as u32
}

/// What the marks are read from, at a stage's play's end.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    /// The attacks the player sent.
    pub sent: Vec<Sent>,
    /// The knockout as the win's line of a stage of two read it, where
    /// one did: the mark goes by it, not by `sent` as it is now.
    pub knockout: Option<bool>,
    /// Their steps, where the stage's charts adapt.
    pub climb: Option<Climb>,
    /// Their battle shocks, where any went into the play.
    pub shocks: Option<Shocks>,
    /// Their lowest life over the play, `0..=1`.
    pub lowest_life: f32,
}

/// An attack the player sent was still active when its recipient went
/// out.
pub fn knockout(sent: &[Sent]) -> bool {
    sent.iter().any(|s| {
        s.out_us
            .is_some_and(|out| s.committed_us <= out && out <= s.clear_us)
    })
}

/// A step down, later a step up, and the play ends at or above the chart
/// it started on.
pub fn climbed_back(climb: &Climb) -> bool {
    let Some(down) = climb.steps.iter().position(|&(up, _)| !up) else {
        return false;
    };
    let up_after = climb.steps[down + 1..].iter().any(|&(up, _)| up);
    let end = climb.steps.last().map_or(climb.start, |&(_, h)| h);
    up_after && end >= climb.start
}

/// None stepped on, at least one avoided, none pending.
pub fn every_shock_dodged(shocks: Shocks) -> bool {
    shocks.hit == 0 && shocks.avoided >= 1 && shocks.pending == 0
}

/// Life never under [`NEVER_IN_TROUBLE_LIFE`], where an attack reached
/// the field, and no shock still due in the play (it may yet cost life).
pub fn never_in_trouble(shocks: Option<Shocks>, lowest_life: f32) -> bool {
    shocks.is_some_and(|s| s.total() >= 1 && s.due == 0) && lowest_life >= NEVER_IN_TROUBLE_LIFE
}

/// The feats done, highest first, whatever came of the play: whether they
/// are its player's marks (it competes, has not failed, is under DDI) is
/// [`super::Battle::marks_now`]'s to say.
pub fn earned(f: &Facts) -> Vec<BattleMark> {
    BattleMark::ALL
        .into_iter()
        .filter(|m| match m {
            BattleMark::Knockout => f.knockout.unwrap_or_else(|| knockout(&f.sent)),
            BattleMark::ClimbedBack => f.climb.as_ref().is_some_and(climbed_back),
            BattleMark::EveryShockDodged => f.shocks.is_some_and(every_shock_dodged),
            BattleMark::NeverInTrouble => never_in_trouble(f.shocks, f.lowest_life),
        })
        .collect()
}

/// The marks' names for a log record (English), highest first.
pub fn names(marks: &[BattleMark]) -> String {
    if marks.is_empty() {
        return "none".into();
    }
    marks
        .iter()
        .map(|m| m.name())
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sent(committed_us: i64, clear_us: i64, out_us: Option<i64>) -> Sent {
        Sent {
            committed_us,
            clear_us,
            out_us,
        }
    }

    /// Knockout: the recipient out while the attack was active, from its
    /// commitment to its clearing, both ends included; never where the
    /// device does not know they went out.
    #[test]
    fn a_knockout_is_an_attack_still_active_as_its_recipient_went_out() {
        assert!(knockout(&[sent(10, 20, Some(15))]));
        assert!(knockout(&[sent(10, 20, Some(10))]));
        assert!(knockout(&[sent(10, 20, Some(20))]));
        // Out after it cleared, or before it was committed.
        assert!(!knockout(&[sent(10, 20, Some(21))]));
        assert!(!knockout(&[sent(10, 20, Some(9))]));
        // Out not known (still in, or their stream behind): not guessed.
        assert!(!knockout(&[sent(10, 20, None)]));
        assert!(!knockout(&[]));
        // One of several is enough.
        assert!(knockout(&[sent(10, 20, None), sent(30, 40, Some(35))]));
    }

    /// Climbed back: a step down, a step up after it, and the end at or
    /// above the start.
    #[test]
    fn climbed_back_is_down_then_up_ending_at_or_above_the_start() {
        let c = |start, steps: &[(bool, i32)]| Climb {
            start,
            steps: steps.to_vec(),
        };
        assert!(climbed_back(&c(0, &[(false, -1), (true, 0)])));
        assert!(climbed_back(&c(0, &[(false, -1), (true, 0), (true, 1)])));
        assert!(climbed_back(&c(
            1,
            &[(true, 2), (false, 1), (false, 0), (true, 1)]
        )));
        // Up, then down: no climb back.
        assert!(!climbed_back(&c(0, &[(true, 1), (false, 0)])));
        // Down and up, ending below the start.
        assert!(!climbed_back(&c(
            0,
            &[(false, -1), (false, -2), (true, -1)]
        )));
        // Down then up, then down again below the start.
        assert!(!climbed_back(&c(0, &[(false, -1), (true, 0), (false, -1)])));
        // Down alone, up alone, no step.
        assert!(!climbed_back(&c(0, &[(false, -1)])));
        assert!(!climbed_back(&c(0, &[(true, 1)])));
        assert!(!climbed_back(&c(0, &[])));
        // Started on an easier chart of their own (revision 23): down,
        // then back up to it.
        assert!(climbed_back(&c(-1, &[(false, -2), (true, -1)])));
    }

    /// Every shock dodged: none hit, one avoided at least, none pending
    /// (a shock still to come or in its window at the end gives none).
    #[test]
    fn every_shock_dodged_is_none_hit_one_avoided_none_pending() {
        let s = |hit, avoided, pending| Shocks {
            hit,
            avoided,
            pending,
            due: 0,
        };
        assert!(every_shock_dodged(s(0, 1, 0)));
        assert!(every_shock_dodged(s(0, 8, 0)));
        assert!(!every_shock_dodged(s(1, 7, 0)));
        assert!(!every_shock_dodged(s(0, 0, 0)));
        assert!(!every_shock_dodged(s(0, 7, 1)));
        assert!(!every_shock_dodged(s(0, 0, 4)));
    }

    /// Never in trouble: the life never under one half, an attack having
    /// reached the field.
    #[test]
    fn never_in_trouble_is_life_never_under_half_under_attack() {
        let reached = Some(Shocks {
            hit: 1,
            avoided: 3,
            pending: 0,
            due: 0,
        });
        assert!(never_in_trouble(reached, 0.5));
        assert!(never_in_trouble(reached, 1.0));
        assert!(!never_in_trouble(reached, 0.499));
        // No attack reached the field.
        assert!(!never_in_trouble(None, 1.0));
        assert!(!never_in_trouble(Some(Shocks::default()), 1.0));
        // Shocks still to come after the play's end count: they reached
        // the field, and never land.
        let coming = Some(Shocks {
            hit: 0,
            avoided: 0,
            pending: 4,
            due: 0,
        });
        assert!(never_in_trouble(coming, 0.9));
        // One due before the play's end, as its marks are read: it may yet
        // be stepped on (review 8).
        let due = Shocks {
            hit: 0,
            avoided: 3,
            pending: 1,
            due: 1,
        };
        assert!(!never_in_trouble(Some(due), 0.9));
        assert!(!every_shock_dodged(due));
    }

    /// The marks earned, highest first, in the decided order.
    #[test]
    fn the_marks_earned_come_highest_first() {
        let all = Facts {
            sent: vec![sent(0, 10, Some(5))],
            knockout: None,
            climb: Some(Climb {
                start: 0,
                steps: vec![(false, -1), (true, 0)],
            }),
            shocks: Some(Shocks {
                hit: 0,
                avoided: 4,
                pending: 0,
                due: 0,
            }),
            lowest_life: 0.6,
        };
        assert_eq!(earned(&all), BattleMark::ALL);
        assert_eq!(
            names(&earned(&all)),
            "knockout, climbed back, every shock dodged, never in trouble"
        );
        let some = Facts {
            sent: vec![sent(0, 10, None)],
            climb: None,
            ..all.clone()
        };
        assert_eq!(
            earned(&some),
            [BattleMark::EveryShockDodged, BattleMark::NeverInTrouble]
        );
        // The knockout goes by the win's line, where one read it.
        let line_said = |knockout, f: &Facts| {
            earned(&Facts {
                knockout: Some(knockout),
                ..f.clone()
            })
            .contains(&BattleMark::Knockout)
        };
        assert!(!line_said(false, &all));
        assert!(line_said(true, &some));
        assert_eq!(earned(&Facts::default()), []);
        assert_eq!(names(&[]), "none");
    }
}
