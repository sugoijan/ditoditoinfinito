//! Settings' pictures drawn ahead (round PL, plan `ui-levels`,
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
/// the home's and the section last visited's alone: a [`Planner`]'s
/// parts, all of them.
pub fn plan(env: &Env, model: &Rc<RefCell<OptionsModel>>, viewport: &Viewport, small: bool) -> Vec<Planned> {
    let mut planner = Planner::new(env, model, viewport, small);
    let mut out = Vec::new();
    while let Some(part) = planner.step() {
        out.extend(part);
    }
    out
}

/// [`plan`] made a part at a time (round S6A: a shell's frame makes one,
/// the list too long to make in one): the home's, the section last
/// visited's cards and its focused chooser first, then the rest of that
/// section's choosers, then the other sections' Basic rows', then their
/// Advanced rows'.
pub struct Planner {
    env: Env,
    model: Rc<RefCell<OptionsModel>>,
    /// The screen's rows and pictures, the home's art alone made (the
    /// cards' come from `card_still`, row by row), nothing laid out.
    screen: OptionsScreen,
    /// Every row in its home, as the choosers and dials read them, made
    /// once (round S6B: each row's chooser made them all again).
    rows: Vec<OptionDef>,
    /// Pixels a point, the device's scale and where a chooser goes.
    k: f32,
    scale: f32,
    area: super::super::chooser::Area,
    /// The section last visited, by its place.
    last: usize,
    small: bool,
    /// Whether the home's tiles show pictures on this screen.
    pictured: bool,
    /// Each source once, the first time it comes.
    seen: HashSet<String>,
    /// The parts made.
    made: usize,
    /// The images files give the home's drawings ([`Planner::images`]).
    images: Vec<(String, f32)>,
}

impl Planner {
    pub fn new(env: &Env, model: &Rc<RefCell<OptionsModel>>, viewport: &Viewport, small: bool) -> Planner {
        let (data, rows) = {
            let model = model.borrow();
            (model.data(), model.home_rows())
        };
        let mut screen = OptionsScreen::new(env.clone(), data, None);
        screen.pictures = Some(super::super::options_shell::pictures(model.clone()));
        screen.make_home_art();
        let (size, zoom, compact) = super::super::compact_fit(env, viewport.screen);
        let picture = screen.home_picture_size(viewport.screen);
        let last = super::last_section()
            .and_then(|id| screen.data.sections.iter().position(|s| s.id == id))
            .unwrap_or(0);
        Planner {
            env: env.clone(),
            model: model.clone(),
            k: zoom * viewport.scale,
            scale: viewport.scale,
            area: OptionsScreen::chooser_area_on(env, size, zoom, compact),
            screen,
            rows,
            last,
            small,
            pictured: picture.is_some(),
            seen: HashSet::new(),
            made: 0,
            images: picture
                .map_or_else(Vec::new, |p| super::super::options_home_art::images(env, p)),
        }
    }

    /// The images files give the home's drawings (Sound's speaker,
    /// Controls' controller, General's 語), at the virtual sides they are
    /// drawn at (round VF): a shell loads them as the home's stills are
    /// drawn ahead, so Settings' first frame has them; none on a screen
    /// whose tiles have no room for a picture.
    pub fn images(&self) -> &[(String, f32)] {
        &self.images
    }

    /// Whether every part is made.
    pub fn done(&self) -> bool {
        self.made >= if self.small { 2 } else { 4 }
    }

    /// The next part of the list, in order; `None` once every part is
    /// made.
    pub fn step(&mut self) -> Option<Vec<Planned>> {
        if self.done() {
            return None;
        }
        let mut out = Vec::new();
        let screen = &self.screen;
        let section = screen.data.sections.get(self.last);
        let choosers = |o: &&OptionDef| screen.data.choosers.contains(&o.id);
        match self.made {
            0 => {
                let home = screen.home_stills(self.k, self.pictured);
                self.push(Tier::Home, home, &mut out);
                if let Some(section) = self.screen.data.sections.get(self.last) {
                    let cards: Vec<Still> = section.options.iter().filter_map(|o| self.screen.card_still(o, self.k)).collect();
                    let first = section.options.iter().find(|o| self.screen.data.choosers.contains(&o.id));
                    let focused = first.map(|o| self.opens(o));
                    self.push(Tier::Section, cards, &mut out);
                    if let Some(focused) = focused {
                        self.push(Tier::Focused, focused, &mut out);
                    }
                }
            }
            1 => {
                let rest: Vec<Still> = section
                    .map(|section| section.options.iter().filter(choosers).skip(1).flat_map(|o| self.opens(o)).collect())
                    .unwrap_or_default();
                if section.is_some() {
                    self.push(Tier::Rest, rest, &mut out);
                }
            }
            n => {
                let (tier, level) = if n == 2 { (Tier::Others, Level::Basic) } else { (Tier::Advanced, Level::Advanced) };
                let mut stills = Vec::new();
                for (i, section) in screen.data.sections.iter().enumerate() {
                    if i == self.last {
                        continue;
                    }
                    let rows: Vec<&OptionDef> = section.options.iter().filter(|o| o.level == level).collect();
                    stills.extend(rows.iter().filter_map(|o| screen.card_still(o, self.k)));
                    stills.extend(rows.iter().flat_map(|o| self.opens(o)));
                }
                self.push(tier, stills, &mut out);
            }
        }
        self.made += 1;
        Some(out)
    }

    /// The stills row `o`'s chooser or dial asks for, where it opens one.
    fn opens(&self, o: &OptionDef) -> Vec<Still> {
        if !self.screen.data.choosers.contains(&o.id) {
            return Vec::new();
        }
        let entry = options_choosers::entry_in(&self.model.borrow(), &o.id, &self.rows);
        let (env, area, scale) = (&self.env, self.area, self.scale);
        match entry {
            Some(Entry::Tiles(spec)) => ChooserDialog::planned(env, spec, area, scale),
            Some(Entry::Dial(spec)) => DialDialog::planned(env, spec, area, scale).into_iter().collect(),
            None => Vec::new(),
        }
    }

    /// `stills` as `tier`'s, put after `out`: each source not seen before,
    /// one skin's together in the order each skin first comes (a stable
    /// sort by that order).
    fn push(&mut self, tier: Tier, stills: Vec<Still>, out: &mut Vec<Planned>) {
        let mut skins: Vec<(Option<String>, String)> = Vec::new();
        let mut group: Vec<(usize, Planned)> = Vec::new();
        for still in stills {
            if !self.seen.insert(still.source.clone()) {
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
    }
}
