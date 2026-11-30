//! What it means when a skin's Lua stops (`docs/plans/lua.md`, "Slowness
//! is not the skin's", round LT): one decision both shells take, so that a
//! slow or busy device never costs a skin its Lua.
//!
//! - **Strikes** ([`STRIKES_RULE`], [`Strikes`]): a stop is held against
//!   the skin only for what the skin did ([`Cause::Skin`]: an error that
//!   ends its Lua, its fuel, the memory or string limit, a host limit).
//!   Its first in a run is remembered; at its second its Lua is off, for
//!   the run or in its stored record (the web's imported skins'
//!   `lua_broken`, [`Verdict::Off`]'s `mark`). A stop of the clock alone
//!   ([`Cause::Clock`], the backstop behind the fuel) is never a strike
//!   and never writes a mark: the next readying tries the Lua again.
//! - **Marks stored before** ([`stored_mark_stands`]): a mark written by a
//!   stop of the clock alone, before this rule, no longer stands.
//! - **A play's frames** ([`FRAME_RULE`], [`FrameCuts`]): a frame whose Lua
//!   the clock cuts short skips the rest of that frame's Lua; the play's
//!   Lua goes on in the next. Only a play whose frames the clock cuts
//!   [`CUTS_BEFORE_REST`] times rests its Lua for the rest of that play
//!   (what it drew holds), and that is the play's alone, never a strike.
//!
//! Pure, and the same for the song's scripts' frames.

use std::collections::HashMap;

use ddi_lua::Failure;

/// The rule a stop is held against a skin by (round LT).
pub const STRIKES_RULE: &str = "lua-strikes-v1";

/// The rule a play's frames cut short by the clock follow (round LT).
pub const FRAME_RULE: &str = "lua-frame-v1";

/// Frames of one play the clock may cut short before the Lua rests for
/// the rest of that play. One late frame (the system took the thread
/// away, a throttled tab, a coarse clock's tick) is nothing; a skin that
/// keeps reaching the backstop costs a play at most this many frames of
/// the frame's clock ([`crate::lua::FrameBudget`]'s seconds) before it
/// rests.
pub const CUTS_BEFORE_REST: u32 = 3;

/// Why a skin's Lua stopped, as far as holding it against the skin goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    /// The clock alone: the backstop behind the fuel, which a slow or
    /// busy device reaches without the skin doing anything wrong.
    Clock,
    /// What the skin did: an error that ends its Lua, its fuel spent, the
    /// memory or string limit, a host limit.
    Skin,
}

impl Cause {
    /// The cause of a failure of the VM: the deadline is the clock's,
    /// anything else the skin's.
    pub fn of(f: &Failure) -> Cause {
        match f {
            Failure::Deadline => Cause::Clock,
            _ => Cause::Skin,
        }
    }
}

/// Why a load of a skin's Lua stopped (the shell then builds the skin
/// natively), and by what.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadStop {
    pub why: String,
    pub cause: Cause,
}

impl LoadStop {
    /// The VM's failure `f`.
    pub fn of(f: &Failure) -> LoadStop {
        LoadStop {
            why: f.to_string(),
            cause: Cause::of(f),
        }
    }

    /// Anything else the skin is (it does not load, say).
    pub fn skin(why: impl Into<String>) -> LoadStop {
        LoadStop {
            why: why.into(),
            cause: Cause::Skin,
        }
    }

    /// What the shells say of it (the log; for a stop held against the
    /// skin, the web's record keeps it, [`stored_mark_stands`] reads it).
    pub fn line(&self) -> String {
        match self.cause {
            Cause::Clock => format!(
                "its Lua's load ran out of time ({}), not held against it; drawn without it for now",
                self.why
            ),
            Cause::Skin => format!("its Lua stopped while loading ({}); drawn without it", self.why),
        }
    }
}

impl std::fmt::Display for LoadStop {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.why)
    }
}

/// Where a skin's Lua being off is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keeping {
    /// For the run alone: desktop's skins (a skin on disk can change
    /// under us) and the web's bundled ones.
    Run,
    /// In the skin's stored record too, until it is imported again: the
    /// web's imported skins (`lua_broken`).
    Stored,
}

/// What a stop comes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Not held against the skin: no strike, nothing written; the next
    /// readying tries its Lua again.
    NotHeld,
    /// Its first strike in this run: the next readying tries again.
    First,
    /// A strike after the first: its Lua is off, and with `mark` its
    /// record says so (written by the shell).
    Off { mark: bool },
}

/// The strikes of a run, by the key a stop counts against
/// (`crate::bundled::strike_key`: a color variant's are its skin's).
#[derive(Clone, Debug, Default)]
pub struct Strikes {
    /// Struck at least once, with the last strike's why.
    once: HashMap<String, String>,
    /// Off, with why.
    off: HashMap<String, String>,
}

impl Strikes {
    /// Skin `key`'s Lua stopped, by `cause`, `why` saying so; its Lua off
    /// would be kept as `keeping` says. What it comes to.
    pub fn stopped(&mut self, key: &str, cause: Cause, why: &str, keeping: Keeping) -> Verdict {
        if cause == Cause::Clock {
            return Verdict::NotHeld;
        }
        if self.once.insert(key.to_string(), why.to_string()).is_none() {
            return Verdict::First;
        }
        self.off.insert(key.to_string(), why.to_string());
        Verdict::Off {
            mark: keeping == Keeping::Stored,
        }
    }

    /// Why skin `key`'s Lua is off for the run, when it is.
    pub fn off(&self, key: &str) -> Option<&str> {
        self.off.get(key).map(String::as_str)
    }

    /// Every skin struck in this run: its key, why (the last time) and
    /// whether its Lua is off.
    pub fn struck(&self) -> Vec<(String, String, bool)> {
        let mut out: Vec<(String, String, bool)> = self
            .once
            .iter()
            .map(|(k, why)| {
                let off = self.off.get(k);
                (k.clone(), off.unwrap_or(why).clone(), off.is_some())
            })
            .collect();
        out.sort();
        out
    }

    /// Forgets skin `key`'s strikes (it was imported again).
    pub fn forget(&mut self, key: &str) {
        self.once.remove(key);
        self.off.remove(key);
    }
}

/// Whether a mark a skin's record kept (the web's `lua_broken`) still
/// stands under [`STRIKES_RULE`]: not one written by a stop of the clock
/// alone (before the rule, the deadline's "took too long" in the load's
/// or the play's line), which is cleared; any other stands, and so does
/// every mark written since, a stop of the clock writing none.
pub fn stored_mark_stands(why: &str) -> bool {
    !why.contains(&format!("({})", Failure::Deadline))
}

/// A play's frames cut short by the clock ([`FRAME_RULE`]); a new play (a
/// retry too) starts with none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameCuts {
    cuts: u32,
}

impl FrameCuts {
    /// A frame of the play ended, `cut` short by the clock or not:
    /// whether the Lua rests for the rest of the play from now on.
    pub fn frame(&mut self, cut: bool) -> bool {
        if cut {
            self.cuts = self.cuts.saturating_add(1);
        }
        self.rests()
    }

    /// Whether the Lua rests for the rest of the play.
    pub fn rests(&self) -> bool {
        self.cuts >= CUTS_BEFORE_REST
    }

    /// Frames the clock cut short so far.
    pub fn cuts(&self) -> u32 {
        self.cuts
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ddi_lua::LimitError;

    #[test]
    fn the_clock_alone_is_never_a_strike() {
        let mut s = Strikes::default();
        for keeping in [Keeping::Run, Keeping::Stored] {
            for _ in 0..10 {
                assert_eq!(
                    s.stopped("dance/slow", Cause::Clock, "took too long", keeping),
                    Verdict::NotHeld
                );
            }
        }
        assert_eq!(s.off("dance/slow"), None);
        assert!(s.struck().is_empty());
    }

    #[test]
    fn what_the_skin_did_counts_as_before() {
        for keeping in [Keeping::Run, Keeping::Stored] {
            let mut s = Strikes::default();
            // Clock stops between them change nothing.
            s.stopped("k", Cause::Clock, "slow", keeping);
            assert_eq!(s.stopped("k", Cause::Skin, "boom", keeping), Verdict::First);
            s.stopped("k", Cause::Clock, "slow", keeping);
            s.stopped("k", Cause::Clock, "slow", keeping);
            assert_eq!(s.off("k"), None);
            assert_eq!(
                s.stopped("k", Cause::Skin, "out of memory", keeping),
                Verdict::Off {
                    mark: keeping == Keeping::Stored
                }
            );
            assert_eq!(s.off("k"), Some("out of memory"));
            assert_eq!(
                s.struck(),
                vec![("k".into(), "out of memory".into(), true)]
            );
            s.forget("k");
            assert_eq!(s.off("k"), None);
            assert_eq!(s.stopped("k", Cause::Skin, "boom", keeping), Verdict::First);
        }
    }

    #[test]
    fn a_failures_cause() {
        assert_eq!(Cause::of(&Failure::Deadline), Cause::Clock);
        for f in [
            Failure::Fuel,
            Failure::Error("x".into()),
            Failure::Compile("x".into()),
            Failure::Limit(LimitError::Memory),
            Failure::Limit(LimitError::StringLength),
        ] {
            assert_eq!(Cause::of(&f), Cause::Skin, "{f:?}");
        }
    }

    #[test]
    fn marks_of_the_clock_alone_are_cleared_once_and_new_marks_stand() {
        // As the web wrote them: the load's line and the play's.
        let load = |e: &Failure| format!("its Lua stopped while loading ({e}); drawn without it");
        let play = |e: &Failure| format!("the skin's Lua stopped ({e}); the built-in skin is drawn");
        assert!(!stored_mark_stands(&load(&Failure::Deadline)));
        assert!(!stored_mark_stands(&play(&Failure::Deadline)));
        for f in [
            Failure::Fuel,
            Failure::Error("Tap.lua:3: attempt to call a nil value".into()),
            Failure::Limit(LimitError::Memory),
        ] {
            assert!(stored_mark_stands(&load(&f)), "{f:?}");
            assert!(stored_mark_stands(&play(&f)), "{f:?}");
        }
        // The shells' lines today: the skin's stands.
        assert!(stored_mark_stands(&LoadStop::of(&Failure::Fuel).line()));
        assert!(stored_mark_stands(&LoadStop::skin("no such skin").line()));
        // Since the rule a mark is written only at a skin's own second
        // strike: it says the skin's why, and stands.
        let mut s = Strikes::default();
        s.stopped("k", Cause::Skin, &load(&Failure::Fuel), Keeping::Stored);
        s.stopped("k", Cause::Clock, &load(&Failure::Deadline), Keeping::Stored);
        let why = load(&Failure::Error("boom".into()));
        assert_eq!(
            s.stopped("k", Cause::Skin, &why, Keeping::Stored),
            Verdict::Off { mark: true }
        );
        assert!(stored_mark_stands(s.off("k").unwrap_or_default()));
    }

    #[test]
    fn a_play_rests_only_after_repeated_cuts() {
        let mut cuts = FrameCuts::default();
        // A late frame here and there.
        for frame in 0..1000 {
            let cut = frame == 10 || frame == 500;
            assert!(!cuts.frame(cut), "{frame}");
        }
        assert_eq!(cuts.cuts(), 2);
        assert!(cuts.frame(true));
        assert!(cuts.rests());
        // A new play starts again.
        let mut next = FrameCuts::default();
        assert!(!next.frame(false));
        assert!(!next.rests());
    }
}
