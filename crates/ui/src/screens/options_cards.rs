//! A section of Settings as cards (round ST2, plan `ui-levels`,
//! section 22): its groups as bands, in the tree's order, each band a grid
//! of cards, a card a setting: its name, its current choice in words and,
//! where it has one, a picture of that choice.
//!
//! - **The picture** (`Art`): a row whose chooser draws stills shows the
//!   still of its current choice, the chooser's own tile (its framing and
//!   settings, `options_choosers::current_in`), asked of the shell as a
//!   chooser asks (`UiRequest::Stills`, the session's kept stills, at the
//!   chooser's natural size, so that the chooser opened on it has it at
//!   once); a chooser's drawing of the 2D pass is drawn here; the switches
//!   shown at Basic draw the thing they add (`options_cards_art`), faded
//!   and struck through when Off. Every other card has its value in words,
//!   set large. Nothing on a card moves.
//! - **States**: focused (the active outline), changed from its default
//!   (an accent dot), a second place (its edge dashed, its home said), and
//!   unavailable (dimmed, the row's note saying why).
//! - **Bands**: a band starts a line of its own, but for one that fits
//!   whole in the rest of the line before it; a band's cards wrap. The
//!   count of the settings changed at Advanced, with Reset and Show, is a
//!   strip across the end. Held upright on a phone (Mock F) the bands fold:
//!   the band of the focused card open, every other one a line saying its
//!   settings' current choices.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ddi_actor::Actor;
use ddi_l10n::msg::{common, options as m};

use super::super::chooser::{self, DrawFn, Picture, Still};
use super::super::dial as chooser_dial;
use super::super::data::{OptionDef, OptionKind};
use super::super::options_levels::CHANGED;
use super::super::{frame, left, right};
use super::OptionsScreen;
use crate::look::{self, Spec, call, quad, quad_at};
use crate::request::UiRequest;
use crate::screen::Cx;

#[cfg(test)]
thread_local! {
    /// How many times every band was laid out ([`OptionsScreen::grid_open`]),
    /// and how many stills' names the cards copied looking for those that
    /// came ([`OptionsScreen::fill_cards`]), for the tests that count them.
    pub(crate) static GRIDS_LAID: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    pub(crate) static SOURCES_COPIED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// A card's height on a wide screen and on a phone held upright, the gap
/// between cards, a band's heading row, the gap under a line of cards.
pub(super) const CARD_H: f32 = 100.0;
const CARD_H_UPRIGHT: f32 = 92.0;
pub(super) const GAP: f32 = 12.0;
pub(super) const HEAD: f32 = 28.0;
/// The count's strip, and a folded band's line (upright).
const STRIP_H: f32 = 56.0;
const FOLD_H: f32 = 46.0;
/// The narrowest a card is before a line has one less.
const CARD_MIN_W: f32 = 210.0;
/// Room inside a card, and its picture's width.
const PAD: f32 = 8.0;
const PICTURE_W: f32 = 66.0;
/// The row whose still a section's tile shows (Mock G).
pub(super) const HOME_PICTURE: &str = super::super::options_tree::HOME_STILL;
/// A lead's lines (a group's paragraph over its band).
const LEAD_SIZE: f32 = 13.0;
const LEAD_LINE: f32 = 17.0;

/// A group of the section's rows, as a band.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Band {
    /// Its name over it (none for a section without groups, and the
    /// count's strip).
    pub heading: Option<String>,
    /// The rows in it, by their place in the section.
    pub rows: Vec<usize>,
    /// The count of those changed at Advanced, Reset and Show: a strip.
    pub strip: bool,
}

/// Where a card is in the cards' frame (its top left) and how large; the
/// band it is in, and its line of cards counted from the top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Place {
    pub at: [f32; 2],
    pub size: [f32; 2],
    pub band: usize,
    pub line: usize,
}

/// The cards laid out: each row's place (none where its band is folded),
/// the headings and leads, the folded bands' lines, the height of all.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Grid {
    pub bands: Vec<Band>,
    pub places: Vec<Option<Place>>,
    /// A band's heading: its band, its top left and width.
    pub heads: Vec<(usize, [f32; 2], f32)>,
    /// A band's lead: its band, the top of its first line, its lines.
    pub leads: Vec<(usize, f32, Vec<String>)>,
    /// Upright: a band's line, its band and top.
    pub folds: Vec<(usize, f32)>,
    pub height: f32,
    pub columns: usize,
}

/// What a card shows of its current choice.
#[derive(Clone)]
pub(super) enum Art {
    /// The chooser's still of it, by the shell, shown as `source`; the
    /// chooser's drawing over it where it has one.
    Still {
        still: Box<Still>,
        over: Option<DrawFn>,
        natural: [f32; 2],
        /// A lane's binding card's cut of the still (round PX-E: one still
        /// of a layout's receptors for all its lanes' cards), and the keys
        /// or controls shown in place of its note.
        lane: Option<([f32; 4], Rc<Vec<crate::keycaps::Keycap>>)>,
    },
    /// A drawing of the 2D pass at the picture's size (the chooser's own,
    /// or what a switch adds), `on` false where it is to show faded and
    /// struck through.
    Drawn { draw: DrawFn, on: bool },
    /// A brand's mark (round TL, `options_cards_art::mark`), or a card of
    /// one action's own drawing (round DA): drawn whole, outside what the
    /// card fades, never struck or tinted.
    Mark { draw: DrawFn },
    /// A controller's Start or Back card (round LR): a drawing of what the
    /// control does, and the control bound to it shown in its note's
    /// place, as a lane's card shows its controls.
    Control {
        draw: DrawFn,
        caps: Rc<Vec<crate::keycaps::Keycap>>,
    },
}

impl Art {
    fn kind(&self) -> &'static str {
        match self {
            Art::Still { .. } => "still",
            Art::Drawn { on: true, .. } => "drawn",
            Art::Drawn { on: false, .. } => "drawn-off",
            Art::Mark { .. } => "mark",
            Art::Control { .. } => "drawn",
        }
    }
}

/// The still `art` is, at `k` pixels a point, if it is one: what a card
/// (and the home's tile) asks for, and what the plan ahead draws.
fn still_of(art: Art, k: f32) -> Option<Still> {
    match art {
        Art::Still { still, natural, .. } => {
            let mut s = *still;
            s.size = chooser::px(natural, k);
            Some(s)
        }
        _ => None,
    }
}

/// The cards' pictures: each row's, made for the section shown; the stills
/// asked for and those drawn.
pub(super) struct Pictures {
    pub art: HashMap<String, Art>,
    /// Alive while the screen is: the stills' owner.
    alive: Rc<()>,
    /// The last request, its sources drawn (the shell fills them in).
    pub asked: chooser::Stills,
    /// The sources shown with their picture.
    pub shown: HashSet<String>,
    /// Asked for again at the next update (uncovered, a new device).
    pub again: bool,
    /// The home's tiles' stills the game draws (round PX-E), by section
    /// id, asked once the home has idled: Look's skins (the player's
    /// first), Gameplay's field.
    pub home: Vec<(String, Vec<Art>)>,
    /// The other sections' tiles' drawings, by section id (round ST4).
    pub homes: Vec<(String, Art)>,
}

impl Default for Pictures {
    fn default() -> Pictures {
        let alive = Rc::new(());
        Pictures {
            art: HashMap::new(),
            asked: chooser::Stills {
                owner: Rc::downgrade(&alive),
                drawn: Rc::new(RefCell::new(HashSet::new())),
                ..chooser::Stills::default()
            },
            alive,
            shown: HashSet::new(),
            again: false,
            home: Vec::new(),
            homes: Vec::new(),
        }
    }
}

/// A switch's card: its side's drawing, faded and struck through by the
/// card where its Off is the thing absent (the On/Off chooser's Off tile
/// is the same, `options_cards_art::side`).
fn switch_art(art: super::super::options_cards_art::SwitchArt, on: bool) -> Option<Art> {
    let super::super::options_cards_art::Art::Drawing(f) = art.art else {
        return None;
    };
    let draw: DrawFn = Rc::new(move |env, size, cx| f(env, size, on || !art.sides, cx));
    Some(Art::Drawn {
        draw,
        on: on || art.sides,
    })
}

/// A card's still's source: one a row.
/// Whether row `id` binds one lane (its card a lane's, round PX-E).
fn is_lane(id: &str) -> bool {
    id.starts_with("keys.lane.") || id.strip_prefix("pad.").is_some_and(|r| r.contains(".lane."))
}

/// A controller's Start or Back card (round LR).
fn is_menu_control(id: &str) -> bool {
    id.strip_prefix("pad.")
        .and_then(|r| r.split_once('.'))
        .is_some_and(|(j, what)| j.parse::<usize>().is_ok() && matches!(what, "start" | "back"))
}

fn source(id: &str) -> String {
    format!("card-still/{id}")
}

/// The card's name.
pub(super) fn card_name(i: usize) -> String {
    format!("Option{i}")
}

/// A row is the count's strip, or This room's bar under its match rules
/// (round ST3).
pub(in crate::screens) fn is_strip(o: &OptionDef) -> bool {
    o.id.starts_with(CHANGED) || o.id == super::super::options_room::APPLY
}

/// Whether a row is a switch Off and On, in the language shown.
pub(crate) fn is_switch(o: &OptionDef) -> bool {
    matches!(&o.kind, OptionKind::Choices(v)
        if v.len() == 2 && v[0] == common::off().as_str() && v[1] == common::on().as_str())
}

/// Whether a row has nothing to do now (no choice, no button): its card
/// is dimmed and says why (its note).
pub(super) fn unavailable(o: &OptionDef) -> bool {
    o.values().is_empty()
}

/// The section's rows as bands: a band from each group's first row (its
/// heading), the count's strip a band of its own.
pub(super) fn bands(rows: &[OptionDef]) -> Vec<Band> {
    let mut out: Vec<Band> = Vec::new();
    for (i, o) in rows.iter().enumerate() {
        let strip = is_strip(o);
        let starts = out.is_empty()
            || o.heading.is_some()
            || strip
            || out.last().is_some_and(|b| b.strip);
        if starts {
            out.push(Band {
                heading: if strip { None } else { o.heading.clone() },
                rows: Vec::new(),
                strip,
            });
        }
        if let Some(b) = out.last_mut() {
            b.rows.push(i);
        }
    }
    out
}

impl OptionsScreen {
    /// Whether the cards are held upright on a phone: their bands fold.
    pub(super) fn upright(&self) -> bool {
        let [w, h] = self.places.screen;
        self.places.compact && w < h
    }

    fn card_h(&self) -> f32 {
        if self.upright() {
            CARD_H_UPRIGHT
        } else {
            CARD_H
        }
    }

    /// How many cards a line has in `w`: as many as are no narrower than
    /// [`CARD_MIN_W`] (two at least where they are 150 wide, upright).
    fn columns(&self, w: f32) -> usize {
        if self.upright() {
            if w >= 2.0 * 150.0 + GAP { 2 } else { 1 }
        } else {
            (((w + GAP) / (CARD_MIN_W + GAP)).floor() as usize).max(1)
        }
    }

    /// A band's lead lines (its first row's paragraph), wrapped to `w`.
    fn band_lead(&self, band: &Band, w: f32) -> Vec<String> {
        band.rows
            .first()
            .and_then(|&r| self.options().get(r))
            .filter(|o| !o.lead.is_empty())
            .map(|o| super::super::dialog::wrap_lines(&o.lead, w - 16.0, LEAD_SIZE))
            .unwrap_or_default()
    }

    /// The band the focused card is in.
    pub(super) fn focused_band(&self) -> usize {
        bands(self.options())
            .iter()
            .position(|b| b.rows.contains(&self.focus))
            .unwrap_or(0)
    }

    /// The cards laid out as they show: upright, every band but the
    /// focused card's folded ([`Self::grid_open`] lays them all out).
    pub(super) fn grid(&self) -> Grid {
        if self.upright() {
            self.grid_folded(self.focused_band())
        } else {
            self.grid_open()
        }
    }

    /// Every band open, as a wide screen shows them (the moves between
    /// cards go by it, upright too).
    pub(super) fn grid_open(&self) -> Grid {
        #[cfg(test)]
        GRIDS_LAID.set(GRIDS_LAID.get() + 1);
        let w = self.places.rows[2];
        let cols = self.columns(w);
        let cw = ((w - GAP * (cols - 1) as f32) / cols as f32).floor();
        let card_h = self.card_h();
        let rows = self.options();
        let bands = bands(rows);
        let mut g = Grid {
            places: vec![None; rows.len()],
            columns: cols,
            ..Grid::default()
        };
        // The top of the line open now (cards placed on it), its column,
        // its height, whether it has a heading row, and whether a lead runs
        // the whole width between that row and its cards.
        let mut line_y: Option<f32> = None;
        let mut line_h = card_h;
        let mut line_head = false;
        let mut line_lead = false;
        let mut col = 0usize;
        let mut line = 0usize;
        let mut y = 0.0;
        for (b, band) in bands.iter().enumerate() {
            let lead = self.band_lead(band, w);
            let has_head = band.heading.is_some();
            let n = band.rows.len();
            // On the line before, where the whole band fits beside it (a
            // lead over that line is where this one's heading would be).
            let inline = line_y.is_some()
                && !band.strip
                && lead.is_empty()
                && !(line_lead && has_head)
                && col > 0
                && col + n <= cols
                && has_head == line_head;
            if inline {
                let ly = line_y.unwrap_or(0.0);
                if has_head {
                    let span = n as f32 * (cw + GAP) - GAP;
                    g.heads.push((b, [col as f32 * (cw + GAP), ly - HEAD], span));
                }
            } else {
                if let Some(ly) = line_y {
                    y = ly + line_h + GAP;
                    line += 1;
                } else if has_head {
                    // A first heading kept off the area's top edge (round
                    // ST1b).
                    y = super::FIRST_HEADING_ROOM;
                }
                if has_head {
                    g.heads.push((b, [0.0, y], w));
                    y += HEAD;
                }
                line_lead = !lead.is_empty();
                if line_lead {
                    let h = lead.len() as f32 * LEAD_LINE + 8.0;
                    g.leads.push((b, y, lead));
                    y += h;
                }
                line_y = Some(y);
                line_head = has_head;
                col = 0;
            }
            for &r in &band.rows {
                if band.strip {
                    if col > 0 {
                        y = line_y.unwrap_or(y) + line_h + GAP;
                        line += 1;
                    } else {
                        y = line_y.unwrap_or(y);
                    }
                    line_y = Some(y);
                    line_h = STRIP_H;
                    g.places[r] = Some(Place {
                        at: [0.0, y],
                        size: [w, STRIP_H],
                        band: b,
                        line,
                    });
                    col = cols;
                    continue;
                }
                if col >= cols {
                    y = line_y.unwrap_or(y) + line_h + GAP;
                    line += 1;
                    line_y = Some(y);
                    col = 0;
                    // A band's second line has no heading row: a band
                    // after it starts a line of its own (round S10).
                    line_head = false;
                    line_lead = false;
                }
                line_h = card_h;
                let ly = line_y.unwrap_or(y);
                g.places[r] = Some(Place {
                    at: [col as f32 * (cw + GAP), ly],
                    size: [cw, card_h],
                    band: b,
                    line,
                });
                col += 1;
            }
        }
        g.height = line_y.map_or(0.0, |ly| ly + line_h);
        g.bands = bands;
        g
    }

    /// Upright: band `open` open, each other one folded to a line saying
    /// its settings' choices; the count's strip as it is.
    fn grid_folded(&self, open: usize) -> Grid {
        let w = self.places.rows[2];
        let cols = self.columns(w);
        let cw = ((w - GAP * (cols - 1) as f32) / cols as f32).floor();
        let card_h = self.card_h();
        let rows = self.options();
        let bands = bands(rows);
        let mut g = Grid {
            places: vec![None; rows.len()],
            columns: cols,
            ..Grid::default()
        };
        let mut y = 0.0;
        let mut line = 0usize;
        for (b, band) in bands.iter().enumerate() {
            if band.strip || band.heading.is_none() || b == open {
                if b == open && band.heading.is_some() {
                    g.folds.push((b, y));
                    y += FOLD_H + 6.0;
                }
                let lead = self.band_lead(band, w);
                if !lead.is_empty() && b == open {
                    let h = lead.len() as f32 * LEAD_LINE + 8.0;
                    g.leads.push((b, y, lead));
                    y += h;
                }
                let mut col = 0;
                for &r in &band.rows {
                    let (size, at) = if band.strip {
                        ([w, STRIP_H], [0.0, y])
                    } else {
                        ([cw, card_h], [col as f32 * (cw + GAP), y])
                    };
                    g.places[r] = Some(Place {
                        at,
                        size,
                        band: b,
                        line,
                    });
                    col += 1;
                    if band.strip || col >= cols {
                        y += size[1] + GAP;
                        line += 1;
                        col = 0;
                    }
                }
                if col > 0 {
                    y += card_h + GAP;
                    line += 1;
                }
            } else {
                g.folds.push((b, y));
                y += FOLD_H + 6.0;
            }
        }
        g.height = (y - 6.0).max(0.0);
        g.bands = bands;
        g
    }

    /// The card a move by the arrows reaches from the focused one: Left
    /// and Right along the cards in their order (on round the lines),
    /// Up and Down to the nearest card of the line above or below, across
    /// bands (by the bands all open); `None` past the ends.
    pub(super) fn card_toward(&self, dx: i32, dy: i32) -> Option<usize> {
        let g = self.grid_open();
        let n = g.places.len();
        let here = g.places.get(self.focus).copied().flatten()?;
        if dx != 0 {
            let to = self.focus as i64 + i64::from(dx);
            return (0..n as i64)
                .contains(&to)
                .then_some(to as usize)
                .filter(|&i| g.places[i].is_some());
        }
        let line = here.line as i64 + i64::from(dy);
        if line < 0 {
            return None;
        }
        let mid = here.at[0] + here.size[0] / 2.0;
        (0..n)
            .filter_map(|i| g.places[i].map(|p| (i, p)))
            .filter(|(_, p)| p.line as i64 == line)
            .min_by(|(_, a), (_, b)| {
                let da = (a.at[0] + a.size[0] / 2.0 - mid).abs();
                let db = (b.at[0] + b.size[0] / 2.0 - mid).abs();
                da.total_cmp(&db)
            })
            .map(|(i, _)| i)
    }

    /// The pictures of the section's cards, made again from the rows (a
    /// new section, new rows): the chooser's tile of each row that has
    /// one, else a switch's drawing.
    pub(super) fn make_pictures(&mut self) {
        self.make_card_art();
        self.make_home_art();
    }

    /// What the section's cards show ([`Self::make_pictures`]).
    fn make_card_art(&mut self) {
        let mut art = HashMap::new();
        for o in self.options() {
            if art.contains_key(&o.id) {
                continue;
            }
            if let Some(a) = self.art_of(o) {
                art.insert(o.id.clone(), a);
            }
        }
        self.pics.art = art;
    }

    /// What the home's tiles show ([`Self::make_pictures`]; the list drawn
    /// ahead, `options::ahead`, needs these alone).
    pub(super) fn make_home_art(&mut self) {
        // The home's stills (round PX-E): Look's (the section of the
        // arrows) a skin each, Gameplay's its field.
        let mut home = Vec::new();
        if let Some(look) = self.data.sections.iter().find(|s| s.options.iter().any(|o| o.is_home(HOME_PICTURE))) {
            // The player's own: the Arrows card's still where it is on
            // Single's four lanes (one still for both), else its own.
            let arrows = look
                .options
                .iter()
                .find(|o| o.is_home(HOME_PICTURE))
                .and_then(|o| self.art_of(o))
                .filter(|a| matches!(a, Art::Still { still, .. } if still.settings.style == "dance-single"));
            let skins: Vec<Art> = (0..super::super::options_home_art::LOOK_SKINS)
                .map_while(|k| match (k, &arrows) {
                    (0, Some(a)) => Some(a.clone()),
                    _ => self.home_art(&format!("home.Look.{k}")),
                })
                .collect();
            if !skins.is_empty() {
                home.push((look.id.clone(), skins));
            }
        }
        for id in ["Gameplay", "Multiplayer"] {
            if self.data.sections.iter().any(|s| s.id == id)
                && let Some(a) = self.home_art(&format!("home.{id}"))
            {
                // Battle's opponents' fields a still of their own.
                let others = (id == "Multiplayer").then(|| self.home_art("home.Multiplayer.others")).flatten();
                home.push((id.to_string(), std::iter::once(a).chain(others).collect()));
            }
        }
        self.pics.home = home;
        // Every section's (round ST4): a drawing of the 2D pass of a
        // current choice (`options_tree::Branch::picture`), nothing for
        // the shell to draw.
        self.pics.homes = self
            .data
            .sections
            .iter()
            .filter(|sec| !self.pics.home.iter().any(|(id, _)| *id == sec.id))
            .filter_map(|sec| {
                // A drawing of the section's own (round PX-B), else a
                // row's card's picture.
                if let Some(draw) = super::super::options_home_art::art(&sec.id, &sec.options) {
                    return Some((sec.id.clone(), Art::Drawn { draw, on: true }));
                }
                let ids = super::super::options_tree::branch(&sec.id)?.picture;
                ids.iter().find_map(|id| {
                    let o = sec.options.iter().find(|o| o.is_home(id))?;
                    // A row's drawing, or its switch's.
                    let a = self
                        .art_of(o)
                        .filter(|a| matches!(a, Art::Drawn { .. }))
                        .or_else(|| {
                            super::super::options_cards_art::switch(&o.id, true)
                                .and_then(|art| switch_art(art, o.index == 1))
                        })?;
                    matches!(a, Art::Drawn { .. }).then(|| (sec.id.clone(), a))
                })
            })
            .collect();
    }

    /// A home tile's still the game draws (`options_home_art::home_still`,
    /// its name `id`), asked of the shell as any card's.
    fn home_art(&self, id: &str) -> Option<Art> {
        use super::CardPicture;
        match self.pictures.as_ref()?(id, &self.data.sections)? {
            CardPicture::Tile(tile, natural) => match tile.picture {
                Picture::Still(sp) => {
                    let over = sp.over.clone();
                    Some(Art::Still {
                        still: Box::new(sp.request(source(id), [0, 0], false)),
                        over,
                        natural,
                        lane: None,
                    })
                }
                _ => None,
            },
            _ => None,
        }
    }

    /// What row `o`'s card shows of its choice, from the rows shown.
    fn art_of(&self, o: &OptionDef) -> Option<Art> {
        use super::CardPicture;
        let picture = self
            .pictures
            .as_ref()
            .filter(|_| {
                self.data.choosers.contains(&o.id)
                    || o.id == super::CALIBRATE
                    || is_lane(&o.id)
                    || is_menu_control(&o.id)
                    // An announcer's own parameter's line (round LR).
                    || o.id.starts_with(super::super::options_model::ANNOUNCER_PARAM)
                    // An announcer's Language, its choice's line (round BP).
                    || o.id == super::super::options_model::ANNOUNCER_LANGUAGE
                    || super::super::options_cards_art::mark(&o.id).is_some()
            })
            .and_then(|f| f(&o.id, &self.data.sections));
        let still = |id: &str, sp: chooser::StillPicture, natural: [f32; 2]| {
            let over = sp.over.clone();
            Art::Still {
                still: Box::new(sp.request(source(id), [0, 0], false)),
                over,
                natural,
                lane: None,
            }
        };
        match picture {
            Some(CardPicture::Tile(tile, natural)) => match tile.picture {
                Picture::Still(sp) => Some(still(&o.id, *sp, natural)),
                Picture::Drawn(draw) => Some(Art::Drawn { draw, on: true }),
                // Its picture standing still (a card never moves).
                Picture::Moving(moving) => Some(Art::Drawn {
                    draw: Rc::new(move |env, size, cx| moving(env, size, 0.0, cx)),
                    on: true,
                }),
            },
            Some(CardPicture::Switch { art, on }) => switch_art(art, on),
            Some(CardPicture::Mark(draw)) => Some(Art::Mark { draw }),
            Some(CardPicture::Control { draw, caps }) => Some(Art::Control {
                draw,
                caps: Rc::new(caps),
            }),
            Some(CardPicture::Lane {
                picture: Picture::Still(sp),
                natural,
                source: shared,
                crop,
                caps,
            }) => Some(Art::Still {
                still: Box::new(sp.request(source(&shared), [0, 0], false)),
                over: None,
                natural,
                lane: Some((crop, Rc::new(caps))),
            }),
            Some(CardPicture::Lane { .. }) => None,
            Some(CardPicture::Dial {
                picture,
                value,
                natural,
            }) => match picture {
                chooser_dial::DialPicture::None => None,
                chooser_dial::DialPicture::Still(make) => Some(still(&o.id, make(value), natural)),
                chooser_dial::DialPicture::Drawn(make) => {
                    let moving = make(value);
                    Some(Art::Drawn {
                        draw: Rc::new(move |env, size, cx| moving(env, size, 0.0, cx)),
                        on: true,
                    })
                }
            },
            // Without a shell's pictures (the developer routes' sample),
            // a switch's drawing all the same.
            None if self.pictures.is_none() => super::super::options_cards_art::switch(&o.id, true)
                .filter(|_| is_switch(o))
                .and_then(|art| switch_art(art, o.index == 1)),
            None => None,
        }
    }

    /// The home's stills at `k` pixels a point, in the order they are
    /// asked for: the player's skin's first, then Gameplay's field and
    /// Battle's (the same skin), Battle's opponents' (the same skin
    /// again: before the others, which would have the preview ready the
    /// player's skin once more, a long frame), then the other skins, one
    /// skin readied after another. Where the tiles have no room for a
    /// picture (`pictured` false, [`Self::home_picture_size`]) the first
    /// alone, shown by none of them: it readies the player's skin, and is
    /// Arrows' card's own where that shows Single, so Look's first cards
    /// come as soon as they would have.
    pub(super) fn home_stills(&self, k: f32, pictured: bool) -> Vec<Still> {
        let mut order: Vec<&Art> = Vec::new();
        for (_, arts) in &self.pics.home {
            order.extend(arts.first());
        }
        let skin = |a: &Art| match a {
            Art::Still { still, .. } => still.settings.noteskin.clone(),
            _ => None,
        };
        let player = order.first().and_then(|a| skin(a));
        let extras = || self.pics.home.iter().flat_map(|(_, arts)| arts.iter().skip(1));
        order.extend(extras().filter(|a| skin(a) == player));
        order.extend(extras().filter(|a| skin(a) != player));
        if !pictured {
            order.truncate(1);
        }
        order.into_iter().filter_map(|art| still_of(art.clone(), k)).collect()
    }

    /// The still row `o`'s card shows at `k` pixels a point, if one.
    pub(super) fn card_still(&self, o: &OptionDef, k: f32) -> Option<Still> {
        still_of(self.art_of(o)?, k)
    }

    /// The stills the section's cards show, asked of the shell (none while
    /// a chooser is up: it asks for its own; given up on the home): those
    /// drawn before come at once.
    pub(super) fn ask_card_stills(&mut self, cx: &mut Cx) {
        if self.env.state.borrow().chooser.is_some() {
            return;
        }
        let k = self.places.zoom * cx.viewport().scale;
        let mut stills: Vec<Still> = Vec::new();
        // The home's pictures, once it has idled (its renderers made
        // ahead first: nothing loads under its entrance): the player's
        // skin's first, then Gameplay's field and Battle's (the same
        // skin), Battle's opponents' (the same skin again: before the
        // others, which would have the preview ready the player's skin
        // once more, a long frame), then the other skins, one skin
        // readied after another.
        // Before, those drawn ahead (round PL): kept already, given at
        // once, none drawn under the entrance.
        let mut ask = chooser::Ask::Draw;
        if self.view == super::View::Home {
            stills = self.home_stills(k, self.home_picture_size(cx.viewport().screen).is_some());
            if !self.warmed {
                ask = chooser::Ask::KeptOnly;
            }
        }
        if self.view == super::View::Section {
            // The focused card's first, then in order.
            let order = std::iter::once(self.focus)
                .chain((0..self.options().len()).filter(|&i| i != self.focus));
            for i in order {
                let Some(o) = self.options().get(i) else {
                    continue;
                };
                if let Some(s) = self.pics.art.get(&o.id).and_then(|a| still_of(a.clone(), k))
                    && !stills.iter().any(|x| x.source == s.source)
                {
                    stills.push(s);
                }
            }
        }
        let again = std::mem::take(&mut self.pics.again);
        // None wanted here: the last request kept (no give-up), so that the
        // stills' preview keeps its skin while Settings is up, as Options'
        // preview kept it before round ST2 (going back to a section with
        // stills then uploads nothing); the shell lets it go once Settings
        // is gone (`Stills::owner`).
        if stills.is_empty() {
            // Once a chooser has gone, the last request again.
            if again && !self.pics.asked.stills.is_empty() {
                let wanted = chooser::Stills {
                    owner: Rc::downgrade(&self.pics.alive),
                    ..self.pics.asked.clone()
                };
                cx.request(UiRequest::Stills(wanted));
            }
            return;
        }
        if stills == self.pics.asked.stills && ask == self.pics.asked.ask && !again {
            return;
        }
        // A row whose still is another now waits for it: its source taken
        // out of those drawn (its old picture shows until the new is in).
        {
            let mut drawn = self.pics.asked.drawn.borrow_mut();
            for s in &stills {
                let before = self.pics.asked.stills.iter().find(|x| x.source == s.source);
                if before.is_some_and(|b| b != s) || (again && before.is_none()) {
                    drawn.remove(&s.source);
                    // Filled in again when it comes (and the cards' state
                    // told so: round PX-A's scenes change with more rows).
                    self.pics.shown.remove(&s.source);
                }
            }
        }
        self.pics.asked.stills = stills;
        self.pics.asked.ask = ask;
        let wanted = chooser::Stills {
            owner: Rc::downgrade(&self.pics.alive),
            ..self.pics.asked.clone()
        };
        cx.request(UiRequest::Stills(wanted));
        if self.view == super::View::Section {
            self.publish();
        }
    }

    /// Whether the cards wait for stills.
    pub(super) fn stills_waiting(&self) -> bool {
        let drawn = self.pics.asked.drawn.borrow();
        self.pics
            .asked
            .stills
            .iter()
            .any(|s| !drawn.contains(&s.source))
    }

    /// Cards whose still came since: built again with it.
    pub(super) fn fill_cards(&mut self, root: &mut Actor, cx: &mut Cx) {
        let came: Vec<String> = {
            let drawn = self.pics.asked.drawn.borrow();
            self.pics
                .asked
                .stills
                .iter()
                .filter(|s| drawn.contains(&s.source) && !self.pics.shown.contains(&s.source))
                .map(|s| {
                    #[cfg(test)]
                    SOURCES_COPIED.set(SOURCES_COPIED.get() + 1);
                    s.source.clone()
                })
                .collect()
        };
        if came.is_empty() {
            return;
        }
        self.pics.shown.extend(came.iter().cloned());
        if self.view == super::View::Home {
            self.home_refresh(root, cx);
            return;
        }
        let grid = self.grid();
        for i in 0..self.options().len() {
            let id = self.options()[i].id.clone();
            // Its still's (a lane's card's is its layout's, shared).
            let own = match self.pics.art.get(&id) {
                Some(Art::Still { still, .. }) => still.source.clone(),
                _ => source(&id),
            };
            if !came.contains(&own) {
                continue;
            }
            let Some(place) = grid.places.get(i).copied().flatten() else {
                continue;
            };
            let fresh = self.card(i, place, cx);
            if let Some(c) = crate::hit::find_mut(root, &card_name(i)) {
                super::super::refill(c, fresh);
            }
        }
        self.publish();
    }

    /// The cards, their bands' headings, leads and folds, scrolled.
    pub(super) fn cards_actor(&self, cx: &mut Cx) -> Actor {
        let env = &self.env;
        let [x, y, w, h] = self.places.rows;
        let grid = self.grid();
        let mut children = Vec::new();
        for &(b, [hx, hy], hw) in &grid.heads {
            if let Some(name) = &grid.bands[b].heading {
                let mut t = look::tracked(
                    env.text(&format!("Band{b}"), name, 11.0, 600, "Faint"),
                    120,
                );
                look::ellipsized(&mut t, hw);
                children.push(left(t, hx + 4.0, hy + HEAD / 2.0 + 2.0));
                // A controller's band lit while it is pressed (round PB).
                let first = grid.bands[b].rows.first().copied().unwrap_or(0);
                let at = [hx + 4.0, hy + HEAD / 2.0 + 2.0];
                children.extend(self.lit_heading(env, first, name, hw, at));
            }
        }
        for (b, top, lines) in &grid.leads {
            // Named by the band's first row, whose lead it is.
            let first = grid.bands[*b].rows.first().copied().unwrap_or(0);
            for (j, l) in lines.iter().enumerate() {
                let mut t = env.text(&format!("Lead{first}.Line{j}"), l, LEAD_SIZE, 400, "Muted");
                call(&mut t, "maxwidth", &[w - 16.0]);
                children.push(left(t, 4.0, top + j as f32 * LEAD_LINE + LEAD_LINE / 2.0));
            }
        }
        for &(b, top) in &grid.folds {
            children.push(self.fold_line(b, top, w, &grid));
        }
        for (i, place) in grid.places.iter().enumerate() {
            if let Some(p) = place {
                children.push(self.card(i, *p, cx));
            }
        }
        let mut f = frame("Rows", children);
        call(&mut f, "y", &[-self.scroll]);
        let mut clip = frame("RowsClip", vec![f]);
        clip.clip = Some(look::ring_clip([w, h]));
        call(&mut clip, "xy", &[x, y]);
        clip
    }

    /// An upright band's line: its name, and folded the choices of its
    /// settings in one line (open, a mark that it is).
    fn fold_line(&self, b: usize, top: f32, w: f32, grid: &Grid) -> Actor {
        let env = &self.env;
        let band = &grid.bands[b];
        let open = band.rows.iter().any(|&r| grid.places[r].is_some());
        let name = format!("Fold{b}");
        let mut plate = env.component(
            "Options.Tile",
            "Panel",
            &Spec::new([w, FOLD_H], ""),
            &format!("{name}.Plate"),
            [0.0, 0.0],
        );
        crate::widgets::set_text(&mut plate, "Title", "");
        let hit = quad_at(
            &format!("{name}.Hit"),
            [w, FOLD_H],
            [0.0, 0.0, 0.0, 0.004],
            [w / 2.0, FOLD_H / 2.0],
        );
        let heading = band.heading.clone().unwrap_or_default();
        let mut title = env.text(&format!("{name}.Name"), &heading, 15.0, 700, "Text");
        let mut c = vec![hit, plate];
        let mark = env.text(
            &format!("{name}.Mark"),
            if open { "▾" } else { "▸" },
            14.0,
            400,
            "Accent",
        );
        c.push(right(mark, w - 14.0, FOLD_H / 2.0));
        // A controller's band lit while it is pressed (round PB).
        let first = band.rows.first().copied().unwrap_or(0);
        c.extend(self.lit_fold(env, first, [w, FOLD_H]));
        if open {
            look::ellipsized(&mut title, w - 60.0);
            c.push(left(title, 14.0, FOLD_H / 2.0));
        } else {
            let tw = (look::mono_width(&heading, 15.0) + 4.0).min(w * 0.45);
            look::ellipsized(&mut title, tw);
            c.push(left(title, 14.0, FOLD_H / 2.0));
            let values: Vec<&str> = band
                .rows
                .iter()
                .filter_map(|&r| self.options().get(r))
                .map(|o| match &o.kind {
                    OptionKind::Actions(_) => "",
                    _ => o.value(),
                })
                .filter(|v| !v.is_empty())
                .collect();
            let mut v = env.text(
                &format!("{name}.Values"),
                &values.join(" · "),
                13.0,
                600,
                "Secondary",
            );
            look::ellipsized(&mut v, (w - tw - 60.0).max(40.0));
            c.push(left(v, 14.0 + tw + 12.0, FOLD_H / 2.0));
        }
        let mut f = frame(&name, c);
        call(&mut f, "xy", &[0.0, top]);
        f
    }

    /// Card `i` at `place`.
    pub(super) fn card(&self, i: usize, place: Place, cx: &mut Cx) -> Actor {
        let env = &self.env;
        let Some(o) = self.options().get(i) else {
            return frame(&card_name(i), Vec::new());
        };
        let name = card_name(i);
        let [w, h] = place.size;
        let mut c = Vec::new();
        c.push(quad_at(
            &format!("{name}.Hit"),
            [w, h],
            [0.0, 0.0, 0.0, 0.004],
            [w / 2.0, h / 2.0],
        ));
        let mut plate = env.component(
            "Options.Tile",
            "Panel",
            &Spec::new([w, h], ""),
            &format!("{name}.Plate"),
            [0.0, 0.0],
        );
        crate::widgets::set_text(&mut plate, "Title", "");
        let also = o.also.is_some();
        if also && let Some(edge) = crate::widgets::part(&mut plate, "Edge") {
            // A second place: its edge dashed instead.
            edge.visible = false;
        }
        c.push(plate);
        if also {
            c.extend(dashes(&name, [w, h], env.color("Line2")));
        }
        // A controller's first card lit while it is pressed (round PB).
        c.extend(self.lit_card(env, i, [w, h]));
        if is_strip(o) {
            c.extend(self.strip_parts(i, o, [w, h]));
            let mut f = frame(&name, c);
            call(&mut f, "xy", &place.at);
            return f;
        }
        let off = unavailable(o);
        let art = self.pics.art.get(&o.id);
        let mut inner = Vec::new();
        let tx = if let Some(art) = art {
            let ph = h - 2.0 * PAD;
            let pw = PICTURE_W.min(w * 0.36);
            let at = [PAD + pw / 2.0, h / 2.0];
            let picture = self.picture(i, art, [pw, ph], at, cx);
            // A brand's mark outside what fades (a card with nothing to
            // press, Twitch access with nothing connected): its owner's
            // colors whole.
            // A controller's Start or Back drawn whole too (round LR):
            // the card has nothing to press, what the control does reads.
            if matches!(art, Art::Mark { .. } | Art::Control { .. }) {
                c.push(picture);
            } else {
                inner.push(picture);
            }
            PAD + pw + 10.0
        } else {
            14.0
        };
        let tw = w - tx - 10.0;
        // Its name, on two lines at most.
        let label = o.name();
        let lines = super::super::dialog::wrap_lines_at_most(&label, tw, 13.0, 2);
        let two = lines.len() > 1;
        for (j, l) in lines.iter().enumerate() {
            let mut t = env.text(&format!("{name}.Label{j}"), l, 13.0, 400, "Muted");
            look::ellipsized(&mut t, tw);
            inner.push(left(t, tx, 18.0 + j as f32 * 16.0));
        }
        // What it says under it: its home where it is a second place,
        // else its note.
        let foot = match &o.also {
            Some(home) => {
                let section = self
                    .data
                    .sections
                    .iter()
                    .find(|s| s.id == *home)
                    .map_or(home.as_str(), |s| s.name.as_str());
                String::from(m::card_home(section))
            }
            None => o.note.clone(),
        };
        let value_y = if two { 58.0 } else { 50.0 };
        match &o.kind {
            // A card read alone (round ST3) shows no buttons to press.
            OptionKind::Actions(_) if o.locked => {
                inner.extend(self.card_buttons(i, o, &[], [w, h], tx, cx));
            }
            // Its control whole beside its drawing (round LR).
            OptionKind::Actions(buttons) if matches!(art, Some(Art::Control { .. })) => {
                c.extend(self.card_buttons(i, o, buttons, [w, h], tx, cx));
            }
            OptionKind::Actions(buttons) => {
                inner.extend(self.card_buttons(i, o, buttons, [w, h], tx, cx));
            }
            kind => {
                let numbers =
                    !o.locked && matches!(kind, OptionKind::Stepper(_) | OptionKind::Slider(_));
                // Minus and plus at its right where it is a number.
                let room = if numbers { tw - 64.0 } else { tw };
                let size = if art.is_none() && !numbers { 20.0 } else { 17.0 };
                let mut v = env.text(&format!("{name}.Value"), o.value(), size, 700, "Text");
                look::ellipsized(&mut v, room.max(24.0));
                inner.push(left(v, tx, value_y + if art.is_none() { 4.0 } else { 0.0 }));
                if numbers {
                    for (k, (part, sign)) in [("Down", "−"), ("Up", "+")].into_iter().enumerate() {
                        let bx = w - 10.0 - 28.0 * (1.5 - k as f32) - 4.0 * (1.0 - k as f32);
                        let mut b = look::component(&*env.look, "Button", &Spec::new([28.0, 28.0], sign));
                        b.name = format!("{name}.{part}");
                        call(&mut b, "xy", &[bx, value_y]);
                        inner.push(b);
                    }
                }
                if let OptionKind::Slider(values) = kind {
                    inner.extend(slider(env, i, o, values.len(), [tx, h - 16.0], tw));
                }
            }
        }
        if !foot.is_empty() && !matches!(o.kind, OptionKind::Actions(_)) {
            let (weight, color) = if o.current { (700, "Accent") } else { (400, "Faint") };
            let mut f = env.text(&format!("{name}.Foot"), &foot, 11.0, weight, color);
            look::ellipsized(&mut f, tw);
            // A slider's track runs along the foot: its note above it
            // (round PX-B: a volume's decibels were under its knob).
            let y = if matches!(o.kind, OptionKind::Slider(_)) {
                (h - 33.0).max(value_y + 20.0)
            } else {
                h - 14.0
            };
            inner.push(left(f, tx, y));
        }
        if o.changed() && o.also.is_none() {
            let mut dot = quad(&format!("{name}.Changed"), [7.0, 7.0], env.color("Accent"));
            call(&mut dot, "cornerradius", &[3.5]);
            call(&mut dot, "xy", &[w - 12.0, 12.0]);
            inner.push(dot);
        }
        let mut content = frame(&format!("{name}.Content"), inner);
        if off {
            content.base_alpha = 0.45;
        }
        c.push(content);
        let mut f = frame(&name, c);
        call(&mut f, "xy", &place.at);
        f
    }

    /// A card's picture, `size` at `at` (its middle): the still in where
    /// it is, else its name waiting; a drawing; faded and struck through
    /// where a switch is Off.
    fn picture(&self, i: usize, art: &Art, size: [f32; 2], at: [f32; 2], cx: &mut Cx) -> Actor {
        let env = &self.env;
        let [pw, ph] = size;
        let mut parts = Vec::new();
        let mut ground = quad("Ground", [pw, ph], env.color("Preview"));
        call(&mut ground, "cornerradius", &[6.0]);
        parts.push(ground);
        match art {
            Art::Still { still, over, natural, lane } => {
                if self.pics.shown.contains(&still.source) {
                    // The chooser's picture, whole, as large as fits (a
                    // lane's cut of it, for a lane's card).
                    let cut = lane.as_ref().map(|(crop, _)| [natural[0] * (crop[2] - crop[0]), natural[1] * (crop[3] - crop[1])]);
                    let shown = cut.unwrap_or(*natural);
                    let k = (pw / shown[0]).min(ph / shown[1]);
                    let fit = [shown[0] * k, shown[1] * k];
                    let (mut p, over) = chooser::still_drawn(
                        env,
                        &still.source,
                        fit,
                        natural[0].max(natural[1]) * self.places.zoom,
                        4.0,
                        over.as_ref(),
                        cx,
                    );
                    if let Some((crop, _)) = lane
                        && let ddi_actor::Kind::Sprite(sprite) = &mut p.kind
                    {
                        sprite.custom = Some(*crop);
                    }
                    parts.push(p);
                    parts.extend(over);
                } else {
                    parts.push(chooser::still_waiting(env, "…", 14.0, pw - 8.0));
                }
            }
            Art::Drawn { draw, on } => {
                let mut p = draw(env, size, cx);
                p.name = "Picture".into();
                // Off: faded and struck through, as the On/Off chooser's
                // Off tile.
                parts.push(if *on {
                    p
                } else {
                    super::super::options_cards_art::struck(env, size, p)
                });
            }
            Art::Mark { draw } | Art::Control { draw, .. } => {
                let mut p = draw(env, size, cx);
                p.name = "Picture".into();
                if super::super::options_flask::holds(&p) {
                    self.flask.set(true);
                }
                parts.push(p);
            }
        }
        let mut f = frame(&format!("{}.Picture", card_name(i)), parts);
        f.clip = Some([-pw / 2.0, -ph / 2.0, pw / 2.0, ph / 2.0]);
        call(&mut f, "xy", &at);
        f
    }

    /// The picture on the home's tile of section `i`, `size` at `at` (its
    /// middle): its arrows' still where it is in (Mock G).
    pub(super) fn home_picture(&self, i: usize, size: [f32; 2], at: [f32; 2], cx: &mut Cx) -> Option<Actor> {
        let s = self.data.sections.get(i)?;
        if let Some((_, art)) = self.pics.homes.iter().find(|(id, _)| *id == s.id) {
            let mut p = self.picture(i, art, size, at, cx);
            p.name = format!("Tile{i}.Picture");
            return Some(p);
        }
        let (_, arts) = self.pics.home.iter().find(|(id, _)| *id == s.id)?;
        let shown = |a: &Art| matches!(a, Art::Still { still, .. } if self.pics.shown.contains(&still.source));
        // The first (the player's skin) shows once it is in, the others
        // as each comes.
        if !arts.first().is_some_and(shown) {
            return None;
        }
        let mut p = if s.id == "Multiplayer" {
            self.battle_picture(&arts[0], arts.get(1).filter(|a| shown(a)), size, at, cx)
        } else if arts.len() == 1 {
            self.picture(i, &arts[0], size, at, cx)
        } else {
            let others: Vec<&Art> = arts.iter().map(|a| if shown(a) { a } else { &arts[0] }).collect();
            self.skins_picture(&others, size, at, cx)
        };
        p.name = format!("Tile{i}.Picture");
        Some(p)
    }

    /// Battle's tile (round PX-E): a field among four, the game's still of
    /// a play in the player's skin (`home.Multiplayer`), the four each a
    /// cell of the opponents' still (`home.Multiplayer.others`: a calmer
    /// play at four other moments), the player's own field's still in
    /// theirs until it is in.
    fn battle_picture(&self, art: &Art, others: Option<&Art>, [pw, ph]: [f32; 2], at: [f32; 2], cx: &mut Cx) -> Actor {
        let env = &self.env;
        let mut ground = quad("Ground", [pw, ph], env.color("Preview"));
        call(&mut ground, "cornerradius", &[6.0]);
        let Art::Still { still, natural, .. } = art else {
            return frame("Picture", vec![ground]);
        };
        let zoom = self.places.zoom;
        let field = |k: Option<usize>, [w, h]: [f32; 2], cx: &mut Cx| -> Option<Actor> {
            let (source, cell, uv) = match (k, others) {
                (Some(k), Some(Art::Still { still, natural: whole, .. })) => {
                    let cells = (whole[0] / natural[0]).round().max(1.0);
                    let c = (k % cells as usize) as f32;
                    (&still.source, *whole, Some([c / cells, 0.0, (c + 1.0) / cells, 1.0]))
                }
                _ => (&still.source, *natural, None),
            };
            let k = (w / natural[0]).min(h / natural[1]);
            let texture = cx.texture(source, cell[0].max(cell[1]) * zoom);
            let mut sprite = ddi_actor::Sprite::new(texture, Vec::new(), [natural[0] * k, natural[1] * k]);
            sprite.custom = uv;
            sprite.shape.hide_unloaded = true;
            Some(look::named(ddi_actor::Kind::Sprite(sprite), "Field"))
        };
        let tile = super::super::options_home_art::battle(env, [pw, ph], &field, cx);
        let mut f = frame("Picture", vec![ground, tile]);
        call(&mut f, "xy", &at);
        f
    }

    /// Look's tile (round PX-E): its skins' stills (each a showcase of the
    /// same notes on Single's four lanes) cut by the 2D pass, a lane each.
    fn skins_picture(&self, arts: &[&Art], [pw, ph]: [f32; 2], at: [f32; 2], cx: &mut Cx) -> Actor {
        let env = &self.env;
        let mut parts = Vec::new();
        let mut ground = quad("Ground", [pw, ph], env.color("Preview"));
        call(&mut ground, "cornerradius", &[6.0]);
        parts.push(ground);
        let Some(Art::Still { natural, .. }) = arts.first() else {
            return frame("Picture", parts);
        };
        let k = (pw / natural[0]).min(ph / natural[1]);
        let [fw, fh] = [natural[0] * k, natural[1] * k];
        // Single's four lanes, the skins in turn where fewer came.
        let lanes = 4;
        for p in 0..lanes {
            let Art::Still { still, natural, .. } = arts[p % arts.len()] else {
                continue;
            };
            let texture = cx.texture(&still.source, natural[0].max(natural[1]) * self.places.zoom);
            let [u, v] = [p as f32 / lanes as f32, (p + 1) as f32 / lanes as f32];
            let mut sprite = ddi_actor::Sprite::new(texture, Vec::new(), [fw / lanes as f32, fh]);
            sprite.custom = Some([u, 0.0, v, 1.0]);
            sprite.shape.hide_unloaded = true;
            let mut a = look::named(ddi_actor::Kind::Sprite(sprite), &format!("Skin{p}"));
            call(&mut a, "xy", &[-fw / 2.0 + fw * (u + v) / 2.0, 0.0]);
            parts.push(a);
        }
        let mut f = frame("Picture", parts);
        f.clip = Some([-pw / 2.0, -ph / 2.0, pw / 2.0, ph / 2.0]);
        call(&mut f, "xy", &at);
        f
    }

    /// An action card's buttons along its foot, the one lit as minus and
    /// plus choose (focused), and its note above them.
    fn card_buttons(&self, i: usize, o: &OptionDef, buttons: &[String], [w, h]: [f32; 2], tx: f32, cx: &mut Cx) -> Vec<Actor> {
        let env = &self.env;
        let name = card_name(i);
        let mut out = Vec::new();
        let mut bx = w - 10.0;
        let by = h - 22.0;
        // As wide as their words, narrower together where they would not
        // fit the card (their words then cut).
        let natural: Vec<f32> = buttons
            .iter()
            .map(|b| look::mono_width(b, 13.0) + 20.0)
            .collect();
        // Beside the picture where there is one.
        let room = w - tx.max(10.0) - 10.0 - 6.0 * buttons.len().saturating_sub(1) as f32;
        let total: f32 = natural.iter().sum();
        let k = if total > room { room / total } else { 1.0 };
        for (j, b) in buttons.iter().enumerate().rev() {
            let bw = (natural[j] * k).max(24.0);
            let mut a = look::component(&*env.look, "Button", &Spec::new([bw, 28.0], b));
            a.name = format!("{name}.Button{j}");
            if let Some(l) = crate::widgets::part(&mut a, "Label") {
                look::ellipsized(l, bw - 12.0);
            }
            call(&mut a, "xy", &[bx - bw / 2.0, by]);
            let lit = i == self.focus && j == o.index && buttons.len() > 1;
            crate::widgets::play(&mut a, if lit { "GainFocus" } else { "LoseFocus" });
            a.finish_tweening();
            out.push(a);
            bx -= bw + 6.0;
        }
        let caps = match self.pics.art.get(&o.id) {
            Some(Art::Still { lane: Some((_, caps)), .. }) | Some(Art::Control { caps, .. }) => Some(caps),
            _ => None,
        };
        if let Some(caps) = caps {
            // A lane's card: its keys or controls as the shortcut
            // indicators draw them, in its note's place (round PX-E).
            // Between its name and its buttons: at full size in a tall
            // card, smaller where a card is short (upright).
            let (top, bottom) = (26.0, by - 16.0);
            let zoom = ((bottom - top) / 28.0).clamp(0.6, 1.0);
            let y = (top + bottom).min(104.0) / 2.0;
            out.extend(self.lane_keys(&name, caps, [tx, y], w - tx - 10.0, zoom, cx));
        } else if !o.note.is_empty() {
            // Its note whole, and its foot, where it has one, a quiet
            // word at its foot, as a choice's card has its note (round PN:
            // Sharing's Server, Default or Custom under its address; round
            // R4: never a note's second line, which may be data).
            let mut n = env.text(&format!("{name}.Note"), &o.note, 12.0, 400, "Secondary");
            look::ellipsized(&mut n, w - tx - 10.0);
            // A name in it cut with its "…", the words kept (round VF).
            if let ddi_actor::Kind::Text(t) = &mut n.kind {
                t.cut_in = o.note_cut.clone();
            }
            out.push(left(n, tx, 52.0));
            if !o.foot.is_empty() {
                let mut f = env.text(&format!("{name}.Foot"), &o.foot, 11.0, 400, "Faint");
                look::ellipsized(&mut f, w - tx - 10.0);
                out.push(left(f, tx, h - 14.0));
            }
        }
        out
    }

    /// A lane's keys or controls `caps` from `x`, `width` at most, along
    /// `y` (their middle), `zoom` their size: as many as fit, the rest
    /// counted, or a word where none plays it.
    fn lane_keys(&self, name: &str, caps: &[crate::keycaps::Keycap], [x, y]: [f32; 2], width: f32, zoom: f32, cx: &mut Cx) -> Vec<Actor> {
        let env = &self.env;
        let mut out = Vec::new();
        if caps.is_empty() {
            let mut t = env.text(&format!("{name}.Keys"), &m::lane_keys_none(), 12.0, 400, "Faint");
            look::ellipsized(&mut t, width);
            out.push(left(t, x, y));
            return out;
        }
        // All of them on one hint, as the footer's shortcuts set several
        // keys; fewer and the rest counted where they do not fit.
        for shown in (1..=caps.len()).rev() {
            let (mut hint, w) = super::super::key_hint(env, &format!("{name}.Keys"), &caps[..shown], "", cx);
            let w = w * zoom;
            let rest = caps.len() - shown;
            let count = if rest > 0 { 28.0 } else { 0.0 };
            if w + count > width && shown > 1 {
                continue;
            }
            // A hint stands round its middle.
            call(&mut hint, "xy", &[x + w / 2.0, y]);
            if zoom < 1.0 {
                call(&mut hint, "zoom", &[zoom]);
            }
            out.push(hint);
            if rest > 0 {
                let mut t = env.text(&format!("{name}.KeysMore"), &m::lane_keys_more(rest as i64), 12.0, 600, "Secondary");
                look::ellipsized(&mut t, count);
                out.push(left(t, x + w + 4.0, y));
            }
            break;
        }
        out
    }

    /// The count's strip: what it says, its buttons at its right.
    fn strip_parts(&self, i: usize, o: &OptionDef, [w, h]: [f32; 2]) -> Vec<Actor> {
        let env = &self.env;
        let name = card_name(i);
        let mut out = Vec::new();
        let buttons = o.values();
        let mut bx = w - 12.0;
        for (j, b) in buttons.iter().enumerate().rev() {
            let bw = look::mono_width(b, 14.0) + 24.0;
            let mut a = look::component(&*env.look, "Button", &Spec::new([bw, 32.0], b));
            a.name = format!("{name}.Button{j}");
            call(&mut a, "xy", &[bx - bw / 2.0, h / 2.0]);
            let lit = i == self.focus && j == o.index;
            crate::widgets::play(&mut a, if lit { "GainFocus" } else { "LoseFocus" });
            a.finish_tweening();
            out.push(a);
            bx -= bw + 8.0;
        }
        let mut t = env.text(&format!("{name}.Label0"), &o.label, 14.0, 600, "Accent");
        look::ellipsized(&mut t, (bx - 24.0).max(40.0));
        // A quiet line under it where the strip has one (This room's bar:
        // where its changes landed since, round RHC).
        if o.note.is_empty() {
            out.push(left(t, 16.0, h / 2.0));
        } else {
            out.push(left(t, 16.0, h / 2.0 - 9.0));
            let mut n = env.text(&format!("{name}.Note0"), &o.note, 12.0, 400, "Muted");
            look::ellipsized(&mut n, (bx - 24.0).max(40.0));
            out.push(left(n, 16.0, h / 2.0 + 10.0));
        }
        out
    }

    /// The pictures' state for the debug view and the tests.
    pub(super) fn cards_state(&self) -> super::super::CardsState {
        let drawn = self.pics.asked.drawn.borrow();
        // This section's stills, whatever else was asked last.
        let sources: Vec<&str> = self
            .options()
            .iter()
            .filter_map(|o| match self.pics.art.get(&o.id) {
                Some(Art::Still { still, .. }) => Some(still.source.as_str()),
                _ => None,
            })
            .collect();
        let asked: Vec<&str> = sources
            .iter()
            .copied()
            .filter(|s| self.pics.asked.stills.iter().any(|x| x.source == *s))
            .collect();
        super::super::CardsState {
            pictures: self
                .options()
                .iter()
                .map(|o| {
                    self.pics
                        .art
                        .get(&o.id)
                        .map_or("words", Art::kind)
                        .to_string()
                })
                .collect(),
            actions: self
                .options()
                .iter()
                .map(|o| match &o.kind {
                    OptionKind::Actions(b) => b.len(),
                    _ => 0,
                })
                .collect(),
            stills: asked.len(),
            drawn: asked.iter().filter(|s| drawn.contains(**s)).count(),
            shown: asked.iter().filter(|s| self.pics.shown.contains(**s)).count(),
            open_band: self
                .upright()
                .then(|| {
                    bands(self.options())
                        .get(self.focused_band())
                        .and_then(|b| b.heading.clone())
                })
                .flatten(),
            preview: self.preview_open,
            layout: self
                .data
                .preview_layout
                .as_ref()
                .map(|o| o.value().to_string())
                .unwrap_or_default(),
            // As every band open has them (`Self::grid_open`).
            columns: self.columns(self.places.rows[2]),
            lit: self.lit_rows(),
        }
    }
}

/// A slider card's track, its fill and knob along its foot.
fn slider(env: &super::super::Env, i: usize, o: &OptionDef, count: usize, [x, y]: [f32; 2], w: f32) -> Vec<Actor> {
    let name = card_name(i);
    let tw = (w - 70.0).max(40.0);
    let f = if count > 1 {
        o.index as f32 / (count - 1) as f32
    } else {
        0.0
    };
    let mut out = vec![quad_at(
        &format!("{name}.Track"),
        [tw + 16.0, 22.0],
        [0.0, 0.0, 0.0, 0.004],
        [x + tw / 2.0, y],
    )];
    let mut track = quad("", [tw, 4.0], env.color("Line2"));
    call(&mut track, "cornerradius", &[2.0]);
    call(&mut track, "xy", &[x + tw / 2.0, y]);
    out.push(track);
    if f > 0.0 {
        let mut fill = quad(&format!("{name}.Fill"), [tw * f, 4.0], env.color("Accent"));
        call(&mut fill, "cornerradius", &[2.0]);
        call(&mut fill, "xy", &[x + tw * f / 2.0, y]);
        out.push(fill);
    }
    let mut knob = quad(&format!("{name}.Knob"), [8.0, 16.0], env.color("Text"));
    call(&mut knob, "cornerradius", &[4.0]);
    call(&mut knob, "xy", &[x + tw * f, y]);
    out.push(knob);
    out
}

/// A dashed edge round a card `size` (a second place).
fn dashes(name: &str, [w, h]: [f32; 2], color: [f32; 4]) -> Vec<Actor> {
    const DASH: f32 = 7.0;
    const SPACE: f32 = 5.0;
    let mut out = Vec::new();
    let mut k = 0;
    let mut along = |len: f32, at: &dyn Fn(f32) -> ([f32; 2], [f32; 2])| {
        let mut s = 6.0;
        while s < len - 6.0 {
            let d = DASH.min(len - 6.0 - s);
            let (size, centre) = at(s + d / 2.0);
            let size = if size[0] > size[1] { [d, size[1]] } else { [size[0], d] };
            out.push(quad_at(&format!("{name}.Dash{k}"), size, color, centre));
            k += 1;
            s += DASH + SPACE;
        }
    };
    along(w, &|x| ([2.0, 1.0], [x, 0.5]));
    along(w, &|x| ([2.0, 1.0], [x, h - 0.5]));
    along(h, &|y| ([1.0, 2.0], [0.5, y]));
    along(h, &|y| ([1.0, 2.0], [w - 0.5, y]));
    out
}
