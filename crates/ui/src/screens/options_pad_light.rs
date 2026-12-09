//! A controller's band lit while one of its controls is held (round PB):
//! two controllers of one kind are told apart by a number ("Xbox Wireless
//! Controller 2"), and which is which in the hand is found by pressing a
//! button. While any control of a connected controller is held (a button,
//! a trigger, a D-pad direction, a stick past its threshold, as the UI
//! core resolves its edges, [`crate::Ui::held_pads`]), that controller's
//! band in Settings → Controls is lit: its heading again in the accent
//! over the quiet one, and a thin accent bar along its first card's left
//! edge (the card with Bind, Clear and Details; upright, along its folded
//! band's line too). Never the focus outline, which means focus; nothing
//! scrolled to. Gone when nothing of it is held, faded over [`FADE`], at
//! once under reduced motion.
//!
//! The light is in addition to what a press does (it moves, opens,
//! binds), never a mode: it is read from the controls held, whatever
//! they were pressed as, a binding's capture too. Two controllers with the
//! very same id (two of one model where the system tells them apart by
//! nothing) are one band and light it together.

use ddi_actor::Actor;

use super::super::data::OptionDef;
use super::super::{Env, left};
use super::cards::card_name;
use super::{OptionsScreen, View};
use crate::look::{self, call, quad};

/// How long a light takes to go once nothing of its controller is held
/// (none under reduced motion).
pub(super) const FADE: f32 = 0.3;

/// The light's parts: over the heading of the band row `i` heads, along
/// its card and along its folded band's line.
pub(super) fn heading_name(i: usize) -> String {
    format!("Lit{i}.Heading")
}

pub(super) fn card_light_name(i: usize) -> String {
    format!("{}.Lit", card_name(i))
}

pub(super) fn fold_name(i: usize) -> String {
    format!("Lit{i}.Fold")
}

/// The light's alpha as built: whole where lit, else nothing.
fn shown(a: &mut Actor, lit: bool) {
    call(a, "diffusealpha", &[if lit { 1.0 } else { 0.0 }]);
}

/// The heading of the band row `i` heads, again in the accent over the
/// quiet one, as [`super::OptionsScreen::cards_actor`] sets that one.
fn heading(env: &Env, i: usize, text: &str, w: f32, at: [f32; 2], lit: bool) -> Actor {
    let mut t = look::tracked(env.text(&heading_name(i), text, 11.0, 600, "Accent"), 120);
    look::ellipsized(&mut t, w);
    shown(&mut t, lit);
    left(t, at[0], at[1])
}

/// A thin accent bar along the left edge of a card (or a folded band's
/// line) of `size`, inside it.
fn edge(env: &Env, name: &str, [_, h]: [f32; 2], lit: bool) -> Actor {
    let mut bar = quad(name, [3.0, (h - 24.0).max(8.0)], env.color("Accent"));
    call(&mut bar, "cornerradius", &[1.5]);
    call(&mut bar, "xy", &[5.0, h / 2.0]);
    shown(&mut bar, lit);
    bar
}

impl OptionsScreen {
    /// The controller whose first card row `o` is, by id (none for every
    /// other row, a second showing too).
    pub(super) fn pad_of(&self, o: &OptionDef) -> Option<&String> {
        if o.also.is_some() {
            return None;
        }
        self.data
            .pads
            .iter()
            .find(|(row, _)| *row == o.id)
            .map(|(_, pad)| pad)
    }

    /// The heading's light where row `first` (heading a band) is a
    /// controller's first card.
    pub(super) fn lit_heading(
        &self,
        env: &Env,
        first: usize,
        text: &str,
        w: f32,
        at: [f32; 2],
    ) -> Option<Actor> {
        let o = self
            .options()
            .get(first)
            .filter(|o| self.pad_of(o).is_some())?;
        Some(heading(env, first, text, w, at, self.lit_row(o)))
    }

    /// The folded band's light where its first row `first` is a
    /// controller's first card.
    pub(super) fn lit_fold(&self, env: &Env, first: usize, size: [f32; 2]) -> Option<Actor> {
        let o = self
            .options()
            .get(first)
            .filter(|o| self.pad_of(o).is_some())?;
        Some(edge(env, &fold_name(first), size, self.lit_row(o)))
    }

    /// Card `i`'s light where it is a controller's first card.
    pub(super) fn lit_card(&self, env: &Env, i: usize, size: [f32; 2]) -> Option<Actor> {
        let o = self.options().get(i).filter(|o| self.pad_of(o).is_some())?;
        Some(edge(env, &card_light_name(i), size, self.lit_row(o)))
    }

    /// Whether row `o`'s controller shows lit now.
    pub(super) fn lit_row(&self, o: &OptionDef) -> bool {
        self.pad_of(o).is_some_and(|p| self.lit.contains(p))
    }

    /// The first cards lit now, by row id (`pad.1`), in the section's
    /// order (`CardsState::lit`).
    pub(super) fn lit_rows(&self) -> Vec<String> {
        self.options()
            .iter()
            .filter(|o| self.lit_row(o))
            .map(|o| o.id.clone())
            .collect()
    }

    /// Each frame: the lights follow the controllers held (`held`, the
    /// UI's), on those this section has a band of; each part that changed
    /// told so, at once where it lights, faded where it goes (at once
    /// under reduced motion).
    pub(super) fn follow_lights(&mut self, held: &[String], root: &mut Actor) {
        let now: Vec<String> = match self.view {
            View::Section => self
                .options()
                .iter()
                .filter_map(|o| self.pad_of(o))
                .filter(|p| held.contains(p))
                .cloned()
                .collect(),
            View::Home => Vec::new(),
        };
        if now == self.lit {
            return;
        }
        let going = if self.env.reduced() {
            "stoptweening;diffusealpha,0".to_string()
        } else {
            format!("stoptweening;linear,{FADE};diffusealpha,0")
        };
        let changed: Vec<(usize, bool)> = self
            .options()
            .iter()
            .enumerate()
            .filter_map(|(i, o)| {
                let p = self.pad_of(o)?;
                let (was, is) = (self.lit.contains(p), now.contains(p));
                (was != is).then_some((i, is))
            })
            .collect();
        for (i, is) in changed {
            for name in [heading_name(i), card_light_name(i), fold_name(i)] {
                if let Some(a) = crate::hit::find_mut(root, &name) {
                    look::run(
                        a,
                        if is {
                            "stoptweening;diffusealpha,1"
                        } else {
                            &going
                        },
                    );
                }
            }
        }
        self.lit = now;
        self.publish();
    }
}
