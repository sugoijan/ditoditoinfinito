//! Settings' pictures drawn ahead (round PL, `docs/plans/ui-levels.md`,
//! section 45): the list of the stills Settings would ask for, in the
//! order they are wanted, made from the options' tree and model as
//! Settings lays them out, without opening any screen. Each still is the
//! very one its card, chooser or dial asks for (its source, its picture,
//! its size at the device's scale), so that the shell's keys find it
//! kept when they do.
//!
//! The order: the home's stills; the cards of the section last visited
//! (Gameplay before any); the chooser or dial of its first card that has
//! one (where a section opens with the focus); the rest of that section's
//! choosers and dials; then every other section's cards, choosers and
//! dials, their Basic rows before their Advanced ones (at Basic, only
//! the rows Basic shows). Within each step the stills of one skin
//! together, so that each skin is readied once.

use std::cell::RefCell;
use std::collections::HashSet;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use ddi_actor::screen::Viewport;

use super::super::chooser::{ChooserDialog, Still};
use super::super::data::OptionDef;
use super::super::dial::DialDialog;
use super::super::options_choosers::{self, Entry};
use super::super::options_model::OptionsModel;
use super::super::Env;
use super::OptionsScreen;
use crate::state::settings::{Level, Settings};

/// How soon a still is wanted, the soonest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tier {
    /// The home's stills.
    Home,
    /// The cards of the section last visited.
    Section,
    /// The chooser or dial of that section's first card that opens one.
    Focused,
    /// That section's other choosers and dials.
    Rest,
    /// The other sections' Basic rows' cards, choosers and dials.
    Others,
    /// The other sections' Advanced rows' (at Advanced alone).
    Advanced,
}

/// A still to draw ahead and how soon it is wanted.
#[derive(Clone, Debug, PartialEq)]
pub struct Planned {
    pub tier: Tier,
    pub still: Still,
}

/// The skins a list drawn ahead may draw with, of `all` (code review 4
/// of 2026-12-10): the bundled ones and those the player chose (Single's
/// and Pump's), never another skin they imported, whose files drawing
/// ahead would read and whose Lua it would run (a stop of it counted
/// against the skin) without the player ever opening its chooser.
/// Desktop lists the bundled skins alone.
pub fn skins(all: &[(String, String)], settings: &Settings) -> Vec<(String, String)> {
    let chosen = |k: &str| settings.noteskin.as_deref() == Some(k) || settings.pump_noteskin.as_deref() == Some(k);
    all.iter()
        .filter(|(k, _)| k.starts_with(ddi_noteskin::bundled::KEY_PREFIX) || chosen(k))
        .cloned()
        .collect()
}

/// What of the settings changes outside Settings and is read by no row
/// and no still (efficiency 1(d) of round S6A): the volumes song select
/// and a play change (their dials' pictures are drawn, not stills), the
/// Twitch features a room's chat used, the songs' own offsets (the
/// results' timing editor), what plays are judged again from; and every
/// play's "last seen" of the sound output and the display. Left out of
/// [`key`], so none of them makes the list again (they never changed it).
/// A controller's last seen stays: it orders the controllers' bands.
const NOT_DRAWN: [&str; 5] = ["volume", "announcer_volume", "twitch_used", "song_offsets", "rejudge_from"];

/// The settings as [`key`] reads them: without [`NOT_DRAWN`] nor the
/// sound outputs' and displays' last seen.
fn drawn_from(settings: &Settings) -> serde_json::Value {
    let mut value = serde_json::to_value(settings).unwrap_or_default();
    if let Some(fields) = value.as_object_mut() {
        for field in NOT_DRAWN {
            fields.remove(field);
        }
        for list in ["audio_profiles", "display_profiles"] {
            let profiles = fields.get_mut(list).and_then(serde_json::Value::as_array_mut);
            for profile in profiles.into_iter().flatten() {
                if let Some(profile) = profile.as_object_mut() {
                    profile.remove("last_seen");
                }
            }
        }
    }
    value
}

/// What the list is made from, in one number: the settings, the
/// language and its level, the section last visited, the screen's size
/// and scale and the skins the list draws with (`skins`, [`skins`] of
/// what the shell lists, as its model has them; `None` where they were
/// not read yet). A shell makes the list again when it changes (a change
/// of a setting, the language, the level, the skins or the window).
pub fn key(settings: &Settings, viewport: &Viewport, skins: Option<&[(String, String)]>) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    drawn_from(settings).to_string().hash(&mut h);
    ddi_l10n::current().tag.hash(&mut h);
    ddi_l10n::advanced().hash(&mut h);
    ddi_l10n::judgments::language().map(|l| l.tag).hash(&mut h);
    super::last_section().hash(&mut h);
    let vp = viewport;
    for x in [vp.screen.width, vp.screen.height, vp.scale, vp.ratio] {
        x.to_bits().hash(&mut h);
    }
    skins.hash(&mut h);
    h.finish()
}

/// The stills Settings would ask for over `model` on a screen of
/// `viewport`, in the order they are wanted; `small` (memory is tight)
/// the home's and the section last visited's alone.
pub fn plan(env: &Env, model: &Rc<RefCell<OptionsModel>>, viewport: &Viewport, small: bool) -> Vec<Planned> {
    let data = model.borrow().data();
    // The screen's rows and pictures, the home's art alone made (the
    // cards' come from `card_still`, row by row), nothing laid out.
    let mut screen = OptionsScreen::new(env.clone(), data, None);
    screen.pictures = Some(super::super::options_shell::pictures(model.clone()));
    screen.make_home_art();
    let (size, zoom, compact) = super::super::compact_fit(env, viewport.screen);
    let k = zoom * viewport.scale;
    let area = OptionsScreen::chooser_area_on(env, size, zoom, compact);
    let opens = |o: &OptionDef| -> Vec<Still> {
        if !screen.data.choosers.contains(&o.id) {
            return Vec::new();
        }
        let entry = options_choosers::entry(&model.borrow(), &o.id);
        match entry {
            Some(Entry::Tiles(spec)) => ChooserDialog::planned(env, spec, area, viewport.scale),
            Some(Entry::Dial(spec)) => DialDialog::planned(env, spec, area, viewport.scale).into_iter().collect(),
            None => Vec::new(),
        }
    };
    let mut out: Vec<Planned> = Vec::new();
    // Each source once, the first time it comes.
    let mut seen: HashSet<String> = HashSet::new();
    let mut push = |tier: Tier, stills: Vec<Still>, out: &mut Vec<Planned>| {
        // One skin's together, in the order each skin first comes (a
        // stable sort by that order).
        let mut skins: Vec<(Option<String>, String)> = Vec::new();
        let mut group: Vec<(usize, Planned)> = Vec::new();
        for still in stills {
            if !seen.insert(still.source.clone()) {
                continue;
            }
            let skin = (still.settings.noteskin.clone(), still.settings.style.clone());
            let i = match skins.iter().position(|s| *s == skin) {
                Some(i) => i,
                None => {
                    skins.push(skin);
                    skins.len() - 1
                }
            };
            group.push((i, Planned { tier, still }));
        }
        group.sort_by_key(|(i, _)| *i);
        out.extend(group.into_iter().map(|(_, p)| p));
    };
    push(Tier::Home, screen.home_stills(k), &mut out);
    let sections = &screen.data.sections;
    let last = super::last_section()
        .and_then(|id| sections.iter().position(|s| s.id == id))
        .unwrap_or(0);
    if let Some(section) = sections.get(last) {
        let cards: Vec<Still> = section.options.iter().filter_map(|o| screen.card_still(o, k)).collect();
        push(Tier::Section, cards, &mut out);
        let mut rows = section.options.iter().filter(|o| screen.data.choosers.contains(&o.id));
        if let Some(first) = rows.next() {
            push(Tier::Focused, opens(first), &mut out);
        }
        let rest: Vec<Still> = rows.flat_map(&opens).collect();
        push(Tier::Rest, rest, &mut out);
    }
    if !small {
        let levels: &[(Tier, Level)] = &[(Tier::Others, Level::Basic), (Tier::Advanced, Level::Advanced)];
        for &(tier, level) in levels {
            let mut stills = Vec::new();
            for (i, section) in sections.iter().enumerate() {
                if i == last {
                    continue;
                }
                let rows: Vec<&OptionDef> = section.options.iter().filter(|o| o.level == level).collect();
                stills.extend(rows.iter().filter_map(|o| screen.card_still(o, k)));
                stills.extend(rows.iter().flat_map(|o| opens(o)));
            }
            push(tier, stills, &mut out);
        }
    }
    out
}
