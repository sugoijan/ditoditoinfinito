//! Settings' lists and actions (round ST5, `docs/plans/ui-levels.md`,
//! section 25: the proposal's "Things"): a card of buttons (a song folder,
//! a device, a controller, a key's lane, the resets, the play history,
//! Calibration, the announcer studio, the privacy note and the terms, a
//! room's CPU opponents…) opens the way every card opens, Enter, a confirm
//! or a tap on it, into the chooser's frame over Settings (its title,
//! Close, its keys in the footer): the thing named, its state and what it
//! does, then a tile an action (a card of one action opens what that
//! action opens at once, as it did). A pick closes it and presses that button
//! as the card's own did (`super::options::THINGS_PRESS`, in the same
//! press, so a browser still lets it start a sound, open a picker or a
//! page): the question, the dialog, the page or the binding it opens are
//! the ones it opened before, step for step. A tap on a button along the
//! card's foot presses that button at once, as before.

use std::rc::Rc;

use super::chooser::{Group, Liveness, Picture, Spec, Tile};
use super::data::{OptionDef, OptionKind};

/// A card of buttons' panel: `None` for a row that is not one, is read
/// alone, or has one button or none: a card of one action opens what that
/// action opens (its question, its dialog, its page) at once, as before;
/// one of none only says something.
pub fn spec(o: &OptionDef) -> Option<Spec> {
    let OptionKind::Actions(buttons) = &o.kind else {
        return None;
    };
    // The count's strip and This room's bar are strips, their buttons
    // along them.
    let strip = o.id.starts_with(super::options_levels::CHANGED) || o.id == super::options_room::APPLY;
    if buttons.len() < 2 || o.locked || strip {
        return None;
    }
    // Named as its card names it (a controller's row by its name).
    let title = if o.label.is_empty() {
        o.heading.clone().unwrap_or_default()
    } else {
        o.label.clone()
    };
    // Its state first (how many, which device, bound or not), then what
    // it does.
    let lead = [o.note.as_str(), o.description.as_str()]
        .into_iter()
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    let tiles = buttons
        .iter()
        .enumerate()
        .map(|(i, b)| Tile {
            group: 0,
            value: i,
            label: b.clone(),
            note: String::new(),
            picture: Picture::Drawn(Rc::new(|_, _, _| crate::look::quad("Words", [0.0, 0.0], [0.0; 4]))),
        })
        .collect();
    Some(Spec {
        title,
        lead,
        legend: String::new(),
        groups: vec![Group {
            id: o.id.clone(),
            heading: None,
            // No action is "chosen": none ringed (the card's lit one is
            // focused, `ChooserDialog::focusing`).
            chosen: usize::MAX,
        }],
        tiles,
        picture: [220.0, 0.0],
        columns: 4,
        live: Liveness::Stills,
        notes: 2,
    })
}
