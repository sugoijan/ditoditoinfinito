//! The game's achievements as rules (plan `steam`, "Achievements"): the
//! goals with their stable ids and thresholds ([`goals`]), who may earn
//! them and with which play ([`play`], [`stage`]), and the progress toward
//! them ([`progress`]), as plain data in and out.
//!
//! Pure: no I/O, no logging, no clock, nothing stored or shown. A goal's
//! id is what stays; its name, description and picture are the screens'
//! (there are none yet), and its threshold and conditions are data
//! ([`Rules`]) so that they can change without a new id.
//!
//! The game asks as a Freeplay play reaches its results and as a Battle
//! stage's result is confirmed (`ddi_ui::state::achievements`). It builds
//! a [`FreeplayPlay`] from the finished play ([`FreeplayPlay::of`]), or a
//! [`Stage`] from the room's confirmed placements and the player's own
//! play, and hands it to a [`Progress`], a Freeplay play's with the
//! history's clears and the halves of Hidden and Sudden it kept
//! ([`Halves`]); what is newly earned comes back as goal ids.

pub mod goals;
pub mod play;
pub mod progress;
pub mod stage;

pub use goals::{Boos, Goal, GoalId, Group, Rules};
pub use play::{FreeplayPlay, Miss, Origin};
pub use progress::{ClearFact, Halves, Progress};
pub use stage::{Seat, Stage};
