//! Options' choosers (plan `ui-levels`, 4.4 and stage 5):
//! which rows open one ([`kind`]) and what its tiles show ([`spec`]),
//! each choice drawn from the settings that choice gives
//! ([`OptionsModel::preview_settings_with`]), so that a tile shows the
//! player's own other options (their skin, their background's brightness,
//! their style).
//!
//! - **Arrows** (`noteskin`) and a skin's parameter that asks for it
//!   (`Preview=Tiles`: Infinito's Note colors): the field alone, its lanes
//!   the tile's width, a made-up phrase of every kind of note in it
//!   ([`showcase`]: the receptors, taps of several quantizations, a long
//!   note, a mine), the skin's name under it. The focused Arrows tile is
//!   live, the others stills; every Note colors tile is live, on one
//!   clock (round CH3; stills under reduced motion).
//! - **Behind the field** (`bg_brightness`, `field_filter`, from either
//!   row): two strips of stills of the field preview, the background at
//!   each side of the field, the brightness's and the darkening's.
//! - **Limit jumps** (`at_once`), and its neighbors Fewer notes (`cut`)
//!   and No long notes (`no_holds`): one short phrase of notes, as the
//!   game's own transform leaves it under each choice
//!   ([`ddi_engine::transform::apply`]), the notes left out faint, drawn
//!   in the player's skin, its lanes the tile's width.
//! - **Judgment words** (`ddi.words`): DDI's words in their tiers' colors.
//! - **Touch controls** (`touch_controls`, `touch_size`, `touch_hand`):
//!   a play's screen on a phone held upright, the controls placed and
//!   drawn over it by the game as a play's are (round PX-G,
//!   [`super::options_touch`]).

use std::rc::Rc;

use ddi_chart::{Layout, Note, NoteKind, Tick};
use ddi_engine::transform::{self, TransformOptions};
use ddi_l10n::msg::options as m;

use super::Env;
use super::chooser::{
    DRAWN_POINTER, Group, Liveness, POINTER_BUTTON, Picture, Spec, StillPicture, Tile, PAIR_GAP,
};
use super::data::{OptionDef, OptionSection};
use super::options::CardPicture;
use super::options_model::OptionsModel;
use crate::look::{call, quad};
use crate::screen::Cx;
use crate::state::settings::{BUNDLED, GeneratedBackground, Settings};

/// How a row's chooser draws its tiles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The arrows: a still of the field a choice (`noteskin`).
    Arrows,
    /// A skin's parameter: a still a choice (Note colors).
    Param,
    /// Background brightness and Darken behind the arrows together.
    Behind,
    /// A phrase of notes as the choice leaves it.
    Phrase,
    /// DDI's judgment words.
    Words,
    /// The touch controls on a phone.
    Touch,
    /// Where notes show as they travel down the lanes (Appearance, Lane
    /// cover): the field alone, a stream of notes in it.
    Travel,
    /// The menus' pointer: its art large, drawn by the 2D pass.
    Cursor,
    /// The generated background: its look filling the tile.
    Generated,
    /// An On/Off row: two tiles, each drawing its side, as
    /// [`SwitchDraw`] says (round ST4). Settings' alone: the start
    /// prompt's rows step as before.
    Switch(SwitchDraw),
    /// A number: a dial (`super::options_dials`; round ST4). Settings'
    /// alone.
    Dial,
    /// A rule or a choice that needs a sentence: a tile a choice, a small
    /// diagram and a sentence (`super::options_explained`; round ST5).
    /// Settings' alone.
    Explained,
    /// Round ST5's choosers of pictures (`super::options_pictures`):
    /// Background frame, Opponents' fields, Chat style, Field + hand
    /// layout, Field position, Bindings for, a controller's Button hints.
    /// Settings' alone.
    Pictures,
}

/// What draws an On/Off row's two sides ([`Kind::Switch`]): decided once,
/// with its kind ([`kind`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwitchDraw {
    /// A drawing of each side (`super::options_cards_art::switch`).
    Art,
    /// Each side's scene, the game's play drawn (round PX-A,
    /// `super::options_scenes::switch_picture`).
    Scene,
    /// An announcer's tag: each side a take it says (round PN,
    /// `super::options_takes`).
    Takes,
}

impl Kind {
    /// Settings' own kinds (rounds ST4 and ST5): the start prompt opens
    /// none of them ([`spec`]), its rows step.
    pub fn settings_only(self) -> bool {
        matches!(
            self,
            Kind::Switch(_) | Kind::Dial | Kind::Explained | Kind::Pictures
        )
    }

    /// Whether the start prompt may mark its row of this kind as opening
    /// a chooser (`super::prompt_options::PlayOptions::show`, which marks
    /// only a row whose chooser [`spec`] gives): none of
    /// [`Kind::settings_only`]'s, which the prompt never opens (its Turn,
    /// an Explained row, steps).
    pub fn marked_in_prompt(self) -> bool {
        !self.settings_only()
    }
}

/// What a row of Settings opens: a chooser of tiles, or a dial.
pub enum Entry {
    Tiles(Spec),
    Dial(super::dial::DialSpec),
}

/// What row `id` opens in Settings: its chooser of pictures, its On/Off
/// tiles, its dial; else its choices as tiles of words ([`words`]).
pub fn entry(model: &OptionsModel, id: &str) -> Option<Entry> {
    entry_in(model, id, &model.home_rows())
}

/// [`entry`] from `rows`, every row in its home as
/// [`OptionsModel::home_rows`] gives them: made once by a caller that
/// asks for many rows' (round S6B: the list drawn ahead, which made every
/// row of Settings again for each).
pub fn entry_in(model: &OptionsModel, id: &str, rows: &[OptionDef]) -> Option<Entry> {
    // The rows with these ids, as `OptionsModel::rows_by_id` gives them.
    let of = |ids: &[&str]| -> Vec<OptionDef> {
        rows.iter()
            .filter(|o| o.also.is_none() && ids.contains(&o.id.as_str()))
            .cloned()
            .collect()
    };
    match kind(model, id) {
        Some(Kind::Dial) => super::options_dials::spec_in(model, id, &of(&[id])).map(Entry::Dial),
        Some(kind) => spec_any(model, kind, id, &of(&reads(kind, id)), Make::All).map(Entry::Tiles),
        None => None,
    }
    .or_else(|| words_in(model, id, &of(&[id]), true).map(Entry::Tiles))
}

/// The chooser row `id` opens, if any.
pub fn kind(model: &OptionsModel, id: &str) -> Option<Kind> {
    Some(match id {
        "noteskin" | "pump_noteskin" => Kind::Arrows,
        "appearance" | "lane_cover" => Kind::Travel,
        "cursor_style" => Kind::Cursor,
        "generated_background" | "generated_palette" => Kind::Generated,
        "bg_brightness" | "field_filter" => Kind::Behind,
        "at_once" | "cut" | "no_holds" => Kind::Phrase,
        "ddi.words" => Kind::Words,
        "touch_controls" | "touch_size" | "touch_hand" => Kind::Touch,
        _ if model.param_has_tiles(id) => Kind::Param,
        _ if super::options_dials::is_dial(id) => Kind::Dial,
        // An announcer's tag (round PN): its takes, where a take carries
        // it; else its words.
        _ if id.starts_with(super::options_model::ANNOUNCER_TAG) => {
            super::options_takes::of(model, id)?;
            Kind::Switch(SwitchDraw::Takes)
        }
        _ if switch_art(model, id).is_some() => Kind::Switch(
            if super::options_scenes::switch_picture(id).is_some() {
                SwitchDraw::Scene
            } else {
                SwitchDraw::Art
            },
        ),
        _ if super::options_explained::diagram(id).is_some() => Kind::Explained,
        _ if super::options_pictures::is_picture(id) => Kind::Pictures,
        _ => return None,
    })
}

/// The values of Background brightness a strip offers (Off, 20, 40, 60
/// and 100 %), with the one chosen where it is another.
const BRIGHTNESS: [usize; 5] = [0, 4, 8, 12, 20];

/// Row `id`'s chooser on `model`'s settings.
pub fn spec(model: &OptionsModel, id: &str) -> Option<Spec> {
    let kind = kind(model, id)?;
    if kind.settings_only() {
        return None;
    }
    let ids = reads(kind, id);
    let rows: Vec<OptionDef> = model.rows_by_id(&ids).collect();
    spec_in(model, kind, id, &rows, Make::All)
}

/// Which of a chooser's tiles are made: every one (the chooser), or only
/// row `id`'s chosen value's (a card's picture, [`current_in`]).
#[derive(Clone, Copy)]
pub enum Make<'a> {
    All,
    Chosen(&'a str),
}

impl Make<'_> {
    /// Whether the tile of `row`'s value `i` is made.
    pub fn wants(self, row: &OptionDef, i: usize) -> bool {
        match self {
            Make::All => true,
            Make::Chosen(id) => row.id == id && i == row.index,
        }
    }
}

/// Every row a chooser of `kind` opened from row `id` reads, made at once.
fn reads(kind: Kind, id: &str) -> Vec<&str> {
    match kind {
        Kind::Behind => vec![id, "bg_brightness", "field_filter"],
        Kind::Touch => vec![id, "touch_controls", "touch_size", "touch_hand"],
        _ => vec![id],
    }
}

/// Row `id`'s current choice as its chooser draws it: its tile and the
/// chooser's picture at its natural size, from `rows` (the rows Settings
/// shows now, so that nothing is made again: round ST2's cards); `None`
/// where the row has no chooser.
pub fn current_in(model: &OptionsModel, id: &str, rows: &[OptionDef]) -> Option<(Tile, [f32; 2])> {
    let kind = kind(model, id)?;
    let explained = match kind {
        Kind::Dial => return None,
        // An Explained row of words alone shows its words on its card.
        Kind::Explained => {
            if super::options_explained::diagram(id) != Some(super::options_explained::Diagram::Drawn) {
                return None;
            }
            true
        }
        _ => false,
    };
    let spec = spec_any(model, kind, id, rows, Make::Chosen(id))?;
    let g = spec.groups.iter().position(|g| g.id == id)?;
    let chosen = spec.groups[g].chosen;
    let picture = spec.picture;
    let mut tile = spec
        .tiles
        .into_iter()
        .find(|t| t.group == g && t.value == chosen)?;
    // An Explained diagram is wide: on a card, drawn in its own shape
    // within the card's picture.
    if explained && let Picture::Drawn(draw) = tile.picture {
        let natural = picture;
        tile.picture = Picture::Drawn(Rc::new(move |env, [w, h], cx| {
            let k = (w / natural[0]).min(h / natural[1]);
            draw(env, [natural[0] * k, natural[1] * k], cx)
        }));
    }
    Some((tile, picture))
}

/// What row `id`'s card shows of its current choice, from the rows of
/// `sections` (those Settings shows now): a dial's picture, an On/Off
/// row's drawing (round ST4), else its chooser's tile ([`current_in`]).
pub fn card(model: &OptionsModel, id: &str, sections: &[OptionSection]) -> Option<CardPicture> {
    // Calibration's card, a card of one action, its picture of its own
    // (round PX-D, `super::options_calibration`).
    if id == super::options::CALIBRATE {
        let tile = Tile {
            group: 0,
            value: 0,
            label: String::new(),
            note: String::new(),
            key: String::new(),
            picture: super::options_calibration::still(&model.settings),
        };
        return Some(CardPicture::Tile(tile, super::options_calibration::NATURAL));
    }
    // A brand's mark (round TL: Twitch access's Glitch), whatever the
    // card's state.
    if let Some(draw) = super::options_cards_art::mark(id) {
        return Some(CardPicture::Mark(draw));
    }
    // The home's tiles' stills (round PX-E).
    if id.starts_with("home.") {
        return super::options_home_art::home_still(model, id);
    }
    // A lane's binding card (round PX-E).
    if let Some((layout, lane, caps)) = model.lane_binding(id) {
        return Some(lane_card(model, &layout, lane, caps));
    }
    // A controller's Start or Back card (round LR): what it does, drawn,
    // and the control bound to it.
    if let Some((start, caps)) = model.menu_binding(id) {
        let draw: super::chooser::DrawFn =
            Rc::new(move |env, size, cx| super::options_cards_art::menu_control(env, size, start, cx));
        return Some(CardPicture::Control { draw, caps });
    }
    // An announcer's own parameter (round LR): its value's tile's
    // spectrum, a still.
    if super::options_sounds::param_has_sound(model, id) {
        let spec = words_live(model, id, false)?;
        let chosen = spec.groups.first()?.chosen;
        let tile = spec.tiles.into_iter().find(|t| t.value == chosen)?;
        return Some(CardPicture::Tile(tile, spec.picture));
    }
    let kind = kind(model, id)?;
    // The rows it reads, in the order shown (a second showing too).
    let ids = reads(kind, id);
    let rows: Vec<OptionDef> = sections
        .iter()
        .flat_map(|s| &s.options)
        .filter(|o| ids.contains(&o.id.as_str()))
        .cloned()
        .collect();
    #[cfg(test)]
    ROWS_CLONED.set(ROWS_CLONED.get() + rows.len());
    let rows = &rows[..];
    match kind {
        Kind::Dial => {
            let (picture, value, natural) = super::options_dials::current(model, id, rows)?;
            Some(CardPicture::Dial {
                picture,
                value,
                natural,
            })
        }
        // A switch a scene draws: its side's still, as its tile; an
        // announcer's tag its takes (round PN).
        Kind::Switch(SwitchDraw::Scene | SwitchDraw::Takes) => {
            current_in(model, id, rows).map(|(tile, natural)| CardPicture::Tile(tile, natural))
        }
        Kind::Switch(SwitchDraw::Art) => {
            let art = switch_art(model, id)?;
            let on = rows.iter().find(|r| r.id == id)?.index == 1;
            Some(CardPicture::Switch { art, on })
        }
        _ => current_in(model, id, rows).map(|(tile, natural)| CardPicture::Tile(tile, natural)),
    }
}

/// The most tiles a chooser of words has: a longer list (the speeds, the
/// offsets, the volumes) shows that many of its values evenly spaced, its
/// ends and the value chosen among them (the rest a step away by minus
/// and plus on the card).
pub const WORDS_MOST: usize = 40;

/// A sound output's tile's width.
const OUTPUT_TILE: f32 = 260.0;

/// The chooser a row without pictures opens (round ST2, the interim before
/// the Dial and Explained kinds): its choices as plain tiles of words,
/// none where it has fewer than two.
pub fn words(model: &OptionsModel, id: &str) -> Option<Spec> {
    words_live(model, id, true)
}

/// [`words`], an announcer parameter's spectra `live` or (its card's)
/// stills.
fn words_live(model: &OptionsModel, id: &str, live: bool) -> Option<Spec> {
    let rows: Vec<OptionDef> = model.rows_by_id(&[id]).collect();
    words_in(model, id, &rows, live)
}

/// [`words_live`] from `rows` (row `id`'s among them).
fn words_in(model: &OptionsModel, id: &str, rows: &[OptionDef], live: bool) -> Option<Spec> {
    let row = rows.iter().find(|r| r.is_home(id))?.clone();
    if matches!(row.kind, super::data::OptionKind::Actions(_)) || row.values().len() < 2 {
        return None;
    }
    // The sound outputs: every one, and wide, as their names are long.
    if id == super::options_model::SOUND_OUTPUT {
        let choices = model.output_choices();
        let tiles = (choices.into_iter().enumerate())
            .take(row.values().len())
            .map(|(i, c)| {
                let id = c.output.map_or_else(String::new, |o| o.id);
                Tile::of(&row, i, c.note, Picture::words()).standing_for(id)
            })
            .collect();
        return Some(Spec::of_row(&row, tiles, [OUTPUT_TILE, 0.0], 0));
    }
    let n = row.values().len();
    let mut shown: Vec<usize> = if n <= WORDS_MOST {
        (0..n).collect()
    } else {
        (0..WORDS_MOST)
            .map(|k| (k * (n - 1) + (WORDS_MOST - 1) / 2) / (WORDS_MOST - 1))
            .collect()
    };
    if !shown.contains(&row.index) {
        shown.push(row.index);
    }
    shown.sort_unstable();
    shown.dedup();
    // An announcer's own parameter (round LR): each tile the spectrum of
    // the line it plays, said under its value, its words under it; the
    // focused one live while it is heard.
    if super::options_sounds::param_has_sound(model, id) {
        let (volume, share) = (model.settings.volume, model.settings.announcer_volume);
        let tiles = shown
            .into_iter()
            .map(|i| {
                let name = super::options_sounds::param_scene_name(i);
                let picture = Picture::Moving(super::options_spectrum::voice(name, volume, share, live));
                Tile::of(&row, i, String::new(), picture)
            })
            .collect();
        let mut spec = Spec::of_row(&row, tiles, [220.0, 96.0], 0);
        spec.live = Liveness::Focused;
        return Some(spec);
    }
    let tiles = shown
        .into_iter()
        .map(|i| Tile::of(&row, i, String::new(), Picture::words()))
        .collect();
    // No picture: a tile is its words.
    Some(Spec::of_row(&row, tiles, [150.0, 0.0], 0))
}

/// Switch row `id`'s drawing, where it has one: a row Off and On with a
/// drawing of the thing it adds.
pub fn switch_art(model: &OptionsModel, id: &str) -> Option<super::options_cards_art::SwitchArt> {
    super::options_cards_art::switch(id, model.skin_is_bundled())
}

#[cfg(test)]
thread_local! {
    /// How many tiles the choosers made ([`spec_any`]), for the tests that
    /// count them.
    pub(crate) static TILES_MADE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// How many rows the cards' pictures copied ([`card`]).
    pub(crate) static ROWS_CLONED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Row `id`'s chooser of tiles, Settings' On/Off ones included, with the
/// tiles `make` says.
fn spec_any(
    model: &OptionsModel,
    kind: Kind,
    id: &str,
    rows: &[OptionDef],
    make: Make,
) -> Option<Spec> {
    let spec = match kind {
        Kind::Switch(draw) => switch_spec(model, draw, id, rows, make),
        Kind::Explained => super::options_explained::spec(model, id, rows, make),
        Kind::Pictures => super::options_pictures::spec(model, id, rows, make),
        Kind::Dial => None,
        _ => spec_in(model, kind, id, rows, make),
    };
    #[cfg(test)]
    TILES_MADE.set(TILES_MADE.get() + spec.as_ref().map_or(0, |s| s.tiles.len()));
    spec
}

/// An On/Off row's chooser: two tiles, Off then On (Play then Watch),
/// each its side's drawing and a line of what it means; `None` where the
/// row is not two values.
fn switch_spec(
    model: &OptionsModel,
    draw: SwitchDraw,
    id: &str,
    rows: &[OptionDef],
    make: Make,
) -> Option<Spec> {
    let row = rows.iter().find(|r| r.is_home(id))?;
    if draw == SwitchDraw::Takes {
        return super::options_takes::spec(model, id, row, make);
    }
    let art = switch_art(model, id)?;
    if row.values().len() != 2 {
        return None;
    }
    // Drawn by the game itself (round PX-A): each side's scene, both
    // moving on one clock.
    let scene = super::options_scenes::switch_picture(id);
    let tiles = (0..2)
        .filter(|&i| make.wants(row, i))
        .filter_map(|i| {
            let picture = match scene {
                Some(_) => super::options_scenes::switch(model, id, i == 1)?,
                None => Picture::Drawn(super::options_cards_art::side(art, i == 1)?),
            };
            Some(Tile::of(row, i, art.line(i == 1), picture))
        })
        .collect();
    Some(Spec {
        // A chart beside its version is a still (round PX-G).
        live: if scene.is_some() && !super::options_versions::drawn(id) {
            Liveness::All
        } else {
            Liveness::Stills
        },
        ..Spec::of_row(row, tiles, scene.unwrap_or(SWITCH_PICTURE), 2)
    })
}

/// An On/Off tile's picture: two side by side as large as the room
/// allows, upright as a card's picture is (the drawings are made for that
/// shape).
pub(super) const SWITCH_PICTURE: [f32; 2] = [340.0, 400.0];

/// Row `id`'s chooser from `rows` (those it reads; [`spec`]), with the
/// tiles `make` says.
fn spec_in(
    model: &OptionsModel,
    kind: Kind,
    id: &str,
    rows: &[OptionDef],
    make: Make,
) -> Option<Spec> {
    let row = |id: &str| {
        rows.iter()
            .find(|r| r.is_home(id))
            .filter(|r| !r.values().is_empty())
            .cloned()
    };
    let main = row(id)?;
    let still = |id: &str, i: usize| StillPicture::field(model.preview_settings_with(id, i));
    let one = |id: &str, chosen: usize| Group {
        id: id.to_string(),
        heading: None,
        chosen,
    };
    let mut spec = Spec::of_row(&main, Vec::new(), [170.0, 186.0], 0);
    // A showcase of the notes in `settings`' skin, the field alone, on a
    // layout the row is for: the dance skin's (a pump layout draws the
    // pump skin, whatever the tile chose: review 2, finding 4).
    // The pump skins' row (Pump single): on a pump layout, so that each
    // tile draws the pump skin it names.
    let pump = id == "pump_noteskin";
    let shown = |settings: Settings, picture: [f32; 2]| showcase_in(settings, pump, picture);
    match kind {
        Kind::Arrows => {
            // Five a row at 1280×720, two rows of them.
            spec.picture = ARROWS_PICTURE;
            spec.live = Liveness::Focused;
            for (i, label) in main.values().iter().enumerate() {
                if !make.wants(&main, i) {
                    continue;
                }
                let key = if pump {
                    model.pump_arrows_skin(i)
                } else {
                    model.arrows_skin(i)
                };
                let note = match &key {
                    // A pump skin (round PN): its own art for each panel,
                    // and where it came from (none comes with the game).
                    Some(k) if pump => m::pump_noteskin_own(if k.starts_with(BUNDLED) {
                        "game"
                    } else {
                        model.world.platform.l10n()
                    })
                    .into(),
                    Some(k) if !k.starts_with(BUNDLED) => {
                        m::chooser_imported(model.world.platform.l10n()).into()
                    }
                    // "As above": the Arrows skin, turned for each panel.
                    None if pump => {
                        let name = model.skin_name(model.settings.noteskin.as_deref());
                        let name = name.strip_suffix(ddi_noteskin::bundled::BUNDLED_SUFFIX).unwrap_or(&name);
                        m::pump_noteskin_turned(name).into()
                    }
                    _ => String::new(),
                };
                // A bundled skin's name without the list's "(with the
                // game)": the tiles say only where a skin came from
                // otherwise.
                let label = match &key {
                    Some(k) if k.starts_with(BUNDLED) => label
                        .strip_suffix(ddi_noteskin::bundled::BUNDLED_SUFFIX)
                        .unwrap_or(label)
                        .to_string(),
                    _ => label.clone(),
                };
                spec.tiles.push(Tile {
                    group: 0,
                    value: i,
                    label,
                    note,
                    key: String::new(),
                    picture: if pump && key.is_none() {
                        borrowed(model.preview_settings_with(id, i))
                    } else {
                        shown(model.preview_settings_with(id, i), ARROWS_PICTURE)
                    },
                });
            }
        }
        Kind::Param => {
            // Three side by side as large as the room allows, all moving.
            spec.picture = PARAM_PICTURE;
            spec.columns = 3;
            spec.live = Liveness::All;
            for (i, label) in main.values().iter().enumerate() {
                if !make.wants(&main, i) {
                    continue;
                }
                spec.tiles.push(Tile {
                    group: 0,
                    value: i,
                    label: label.clone(),
                    note: String::new(),
                    key: String::new(),
                    picture: shown(model.preview_settings_with(id, i), PARAM_PICTURE),
                });
            }
        }
        Kind::Behind => {
            let (bright, filter) = (row("bg_brightness")?, row("field_filter")?);
            spec.title = m::chooser_behind().into();
            spec.lead = m::chooser_behind_lead().into();
            // Both strips whole at 1280×720, the field's background at
            // each side of it.
            spec.picture = [224.0, 150.0];
            spec.columns = 5;
            spec.groups = vec![
                Group {
                    heading: Some(bright.label.clone()),
                    ..one("bg_brightness", bright.index)
                },
                Group {
                    heading: Some(filter.label.clone()),
                    ..one("field_filter", filter.index)
                },
            ];
            let mut values: Vec<usize> = BRIGHTNESS
                .into_iter()
                .filter(|&i| i < bright.values().len())
                .collect();
            if !values.contains(&bright.index) {
                values.push(bright.index);
                values.sort_unstable();
            }
            for i in values {
                if !make.wants(&bright, i) {
                    continue;
                }
                spec.tiles.push(Tile {
                    group: 0,
                    value: i,
                    label: bright.values()[i].clone(),
                    note: String::new(),
                    key: String::new(),
                    picture: still("bg_brightness", i),
                });
            }
            for (i, label) in filter.values().iter().enumerate() {
                if !make.wants(&filter, i) {
                    continue;
                }
                spec.tiles.push(Tile {
                    group: 1,
                    value: i,
                    label: label.clone(),
                    note: String::new(),
                    key: String::new(),
                    picture: still("field_filter", i),
                });
            }
        }
        Kind::Phrase => {
            spec.picture = PHRASE_PICTURE;
            spec.columns = 3;
            spec.legend = m::chooser_left_out().into();
            let notes = phrase(id);
            let previews: Vec<Settings> = (0..main.values().len())
                .map(|i| model.preview_settings_with(id, i))
                .collect();
            let cuts: Vec<TransformOptions> = previews.iter().map(|s| s.transform).collect();
            // The rows some choice changes: marked in every tile alike.
            let single = Layout::dance_single();
            let rows = Rc::new(rows_changed(&notes, &cuts, &single));
            for ((i, label), mut settings) in main.values().iter().enumerate().zip(previews) {
                if !make.wants(&main, i) {
                    continue;
                }
                // The phrase is Single's, read downwards.
                settings.style = "dance-single".into();
                settings.reverse = false;
                plain_notes(&mut settings);
                let kept = kept_by(&notes, &cuts[i], &single);
                let phrase = phrase_still(&notes, &kept, 4, PHRASE_PICTURE);
                let over = {
                    let (notes, kept, rows, phrase) =
                        (notes.clone(), kept.clone(), rows.clone(), phrase.clone());
                    let mark = phrase_mark();
                    Rc::new(move |env: &Env, size: [f32; 2], _: &mut Cx| {
                        mark_phrase(env, mark, &phrase, &notes, &kept, &rows, 4, size)
                    }) as super::chooser::DrawFn
                };
                spec.tiles.push(Tile {
                    group: 0,
                    value: i,
                    label: label.clone(),
                    note: String::new(),
                    key: String::new(),
                    picture: StillPicture::field_alone(settings, phrase, Some(over)),
                });
            }
        }
        Kind::Words => {
            spec.picture = [290.0, 400.0];
            spec.columns = 4;
            for (i, label) in main.values().iter().enumerate() {
                if !make.wants(&main, i) {
                    continue;
                }
                let words = model.preview_settings_with(id, i).judgment_words.words();
                spec.tiles.push(Tile {
                    group: 0,
                    value: i,
                    label: label.clone(),
                    note: String::new(),
                    key: String::new(),
                    picture: Picture::Drawn(Rc::new(move |env, size, _| {
                        draw_words(env, words, size)
                    })),
                });
            }
        }
        Kind::Touch => {
            // A play's screen on a phone held upright, its touch controls
            // drawn over it by the game (round PX-G,
            // `super::options_touch`): Extra button's always, on a layout
            // with an extra button where the player's has none. The row
            // opened first, its words the chooser's (its tiles are tall:
            // the focus, on the first strip's choice, starts on it).
            spec.title = row(id).map_or(spec.title, |r| r.label);
            spec.lead = row(id).map_or(spec.lead, |r| r.description);
            spec.picture = super::options_touch::PICTURE;
            spec.columns = 3;
            spec.live = Liveness::Focused;
            spec.groups.clear();
            let rest = ["touch_controls", "touch_size", "touch_hand"].into_iter().filter(|r| *r != id);
            for rid in std::iter::once(id).chain(rest) {
                let Some(r) = row(rid) else {
                    continue;
                };
                let g = spec.groups.len();
                spec.groups.push(Group {
                    heading: Some(r.label.clone()),
                    ..one(rid, r.index)
                });
                let layout = super::options_touch::layout_for(rid, &model.settings.style);
                for (i, label) in r.values().iter().enumerate() {
                    if !make.wants(&r, i) {
                        continue;
                    }
                    let s = model.preview_settings_with(rid, i);
                    spec.tiles.push(Tile {
                        group: g,
                        value: i,
                        label: label.clone(),
                        note: String::new(),
                        key: String::new(),
                        picture: super::options_touch::picture(rid, s, &layout),
                    });
                }
            }
            if spec.groups.is_empty() {
                return None;
            }
        }
        Kind::Travel => {
            // Each choice as the notes travel down to the receptors: the
            // focused tile moving, the rest stills at the moment the
            // phrase stands (notes the whole height of the lanes); Lane
            // cover's four all moving (`LIVE_MOST`).
            spec.picture = TRAVEL_PICTURE;
            spec.columns = 5;
            spec.live = if main.values().len() <= 4 {
                Liveness::All
            } else {
                Liveness::Focused
            };
            for (i, label) in main.values().iter().enumerate() {
                if !make.wants(&main, i) {
                    continue;
                }
                let mut settings = model.preview_settings_with(id, i);
                settings.style = "dance-single".into();
                settings.reverse = false;
                spec.tiles.push(Tile {
                    group: 0,
                    value: i,
                    label: label.clone(),
                    note: String::new(),
                    key: String::new(),
                    picture: StillPicture::field_alone(
                        settings,
                        travel(4, TRAVEL_PICTURE),
                        None,
                    ),
                });
            }
        }
        Kind::Cursor => {
            // The art as large as the tile allows at the size chosen,
            // the focused one charging as a pointer does over a button.
            spec.picture = [300.0, 300.0];
            spec.columns = 3;
            spec.live = Liveness::Focused;
            // The pointer over a tile is that tile's cursor (round PX-J),
            // at the player's size: nothing kept until a pick.
            // (Worked out when the pointer comes to a tile: nothing made
            // for a card's picture.)
            let at = model.previewer();
            let row = id.to_string();
            spec.pointer = Some(Rc::new(move |v: usize| crate::cursor::Preview {
                style: Some(at(&row, v).cursor_style),
                size: None,
            }));
            for (i, label) in main.values().iter().enumerate() {
                if !make.wants(&main, i) {
                    continue;
                }
                let s = model.preview_settings_with(id, i);
                let (style, size) = (s.cursor_style, s.cursor_size);
                spec.tiles.push(Tile {
                    group: 0,
                    value: i,
                    label: label.clone(),
                    note: String::new(),
                    key: String::new(),
                    picture: Picture::Moving(Rc::new(move |env, picture, seconds, cx| {
                        draw_cursor(env, style, size, picture, seconds, cx)
                    })),
                });
            }
        }
        Kind::Generated => {
            // The dusk sky and the four looks, or the look chosen in each
            // palette: each the look itself filling the tile at one moment
            // of a bundled song's music, the focused one running on it.
            // (Off, the plain ground, went with round SK.)
            spec.picture = [300.0, 169.0];
            spec.columns = 3;
            spec.live = Liveness::Focused;
            for (i, label) in main.values().iter().enumerate() {
                if !make.wants(&main, i) {
                    continue;
                }
                let mut settings = model.preview_settings_with(id, i);
                if id == "generated_palette" && settings.generated_background.look().as_picture() {
                    // The sky keeps its own colors: the palettes shown on
                    // the field and lines, a look they color.
                    settings.generated_background = GeneratedBackground::Field;
                }
                let picture = StillPicture::generated(settings);
                spec.tiles.push(Tile {
                    group: 0,
                    value: i,
                    label: label.clone(),
                    note: String::new(),
                    key: String::new(),
                    picture,
                });
            }
        }
        Kind::Switch(_) | Kind::Dial | Kind::Explained | Kind::Pictures => return None,
    }
    Some(spec)
}

/// The notes alone in a tile about the notes (a skin, its colors, the
/// phrases): the player's Appearance and Lane cover, which would hide
/// them, left out.
pub(super) fn plain_notes(settings: &mut Settings) {
    settings.appearance = Default::default();
    settings.lane_cover.mode = Default::default();
}

/// An Appearance or Lane cover tile's picture: tall, so that the notes
/// travel far enough for where they show and vanish to read.
const TRAVEL_PICTURE: [f32; 2] = [200.0, 400.0];

/// The notes an Appearance or Lane cover tile shows, for `lanes` lanes on
/// a picture `size` big: a stream of eighths stepping across the lanes,
/// the whole height of the field, scrolling up round every four beats
/// where the tile is live; standing, notes from the receptors to the
/// bottom, so that a still shows where they show and where they do not.
pub fn travel(lanes: usize, size: [f32; 2]) -> ddi_engine::demo::Phrase {
    use ddi_engine::demo::{Phrase, PhraseNote};
    const B: i64 = ddi_chart::TICKS_PER_BEAT;
    let n = lanes.max(1);
    let steps = [0usize, 1, 2, 3, 2, 1, 0, 3];
    let notes = steps
        .iter()
        .enumerate()
        .map(|(k, &l)| PhraseNote {
            tick: k as i64 * B / 2,
            lane: (l % n) as u8,
            end: None,
            alpha: 1.0,
            mine: false,
        })
        .collect();
    let [w, h] = size;
    let share = 1.0 / n as f32;
    let arrow = w * share;
    let receptors = (0.62 * arrow / h).min(0.2);
    // The field below the receptors, in lane widths: four beats of it.
    let below = h / arrow - receptors * h / arrow;
    let beat = ((below - 0.3) / 4.0).clamp(0.5, 2.0);
    Phrase {
        notes,
        lane: share,
        receptors,
        lead: 0.3,
        beat,
        period: Some(4 * B),
    }
}

/// What the Cursor chooser's tiles and card show (round PX-L): a small
/// piece of a screen at twice its size, a button of the theme and the
/// menus' pointer in style `style` at size `px` twice, in its two forms:
/// its plain one on the ground ([`DRAWN_POINTER`]`0`) and the one it
/// takes over anything that can be pressed on the button
/// ([`DRAWN_POINTER`]`1`), `seconds` into that one's charge (0, still:
/// fully charged, as under reduced motion), the button lit as a button
/// under the mouse is. The system's pointer, which the game cannot draw,
/// its words in the plain one's place over the same button. While the
/// mouse is in a tile the pointer itself is that tile's
/// ([`super::chooser::ChooserDialog`]: its drawn pointers hidden, the
/// button lit only under it, the pointer's form following).
pub(super) fn draw_cursor(
    env: &Env,
    style: crate::state::settings::CursorStyle,
    px: f32,
    size: [f32; 2],
    seconds: f64,
    cx: &mut Cx,
) -> ddi_actor::Actor {
    use crate::state::settings::CursorStyle;
    let [w, h] = size;
    // The scene in a square of 150, at the screen's own proportions (the
    // button as Settings' cards draw theirs, the pointer at its size).
    let side = 150.0;
    let mut parts = Vec::new();
    let label: String = m::chooser_cursor_button().into();
    let bw = (crate::look::mono_width(&label, 13.0) + 28.0).clamp(72.0, 120.0);
    let by = 34.0;
    let mut button = crate::look::component(&*env.look, "Button", &crate::look::Spec::new([bw, 30.0], &label));
    button.name = POINTER_BUTTON.into();
    if let Some(l) = crate::widgets::part(&mut button, "Label") {
        crate::look::ellipsized(l, bw - 12.0);
    }
    call(&mut button, "xy", &[0.0, by]);
    crate::widgets::play(&mut button, "GainFocus");
    button.finish_tweening();
    parts.push(button);
    // Where each form's tip is: the plain one up and left on the ground,
    // the pressable one on the button's right half.
    let plain_at = [-34.0, -36.0];
    let press_at = [bw * 0.22, by + 2.0];
    if style == CursorStyle::System {
        let text = m::chooser_system_pointer();
        // (Wide enough for a Japanese line of nine: システムのカーソル.)
        let lines = super::dialog::wrap_lines(&text, side - 8.0, 15.0);
        let n = lines.len().min(2);
        let mut words = Vec::new();
        for (i, line) in lines.iter().take(2).enumerate() {
            let mut t = env.text("", line, 15.0, 600, "Secondary");
            call(&mut t, "maxwidth", &[side - 6.0]);
            call(&mut t, "y", &[-26.0 + (i as f32 - (n as f32 - 1.0) / 2.0) * 20.0]);
            words.push(t);
        }
        // Words, not a pointer: they stay while the mouse is in the
        // tile, the real pointer over them.
        let mut f = super::frame(SYSTEM_WORDS, words);
        f.decoration = true;
        parts.push(f);
    } else {
        let look = env.presentation().look;
        for (k, at) in [plain_at, press_at].into_iter().enumerate() {
            let spec = crate::cursor::Spec {
                style,
                size: px,
                pos: at,
                seconds,
                // The plain form never charges.
                stage: if k == 0 { 0 } else { crate::cursor::charge(seconds) },
                reduced_motion: seconds == 0.0,
                hit: None,
            };
            // (Empty where the look draws no pointer of its own.)
            let art: Vec<_> = look
                .pointer(&spec)
                .map(|mut art| {
                    bind_art(&mut art, look, cx);
                    art
                })
                .into_iter()
                .collect();
            let mut f = super::frame(&format!("{DRAWN_POINTER}{k}"), art);
            f.decoration = true;
            parts.push(f);
        }
    }
    let mut f = super::frame("Cursor", parts);
    call(&mut f, "zoom", &[w.min(h) / side]);
    f
}

/// The system's tile's words in the plain pointer's place, kept while the
/// mouse is in the tile.
pub const SYSTEM_WORDS: &str = "SystemWords";

/// The menus' pointer in style `style` at size `px` alone, `seconds`
/// into its charge (0, still: fully charged); the system's pointer a
/// plain outline with its words. Where `magnify`, drawn as large as a
/// picture `size` across allows (the sizes read against each other:
/// Settings' General tile, `options_home_art`), else at its own size
/// (Cursor size's dial: the pointer as it will be). The Cursor chooser's
/// tiles draw it with a button, [`draw_cursor`] (round PX-L).
pub(crate) fn draw_cursor_at(
    env: &Env,
    style: crate::state::settings::CursorStyle,
    px: f32,
    size: [f32; 2],
    seconds: f64,
    magnify: bool,
    cx: &mut Cx,
) -> ddi_actor::Actor {
    use crate::state::settings::CursorStyle;
    let [w, h] = size;
    let mut parts = Vec::new();
    // Four times the size chosen, so that the sizes read against each
    // other, within the tile (the art is about half its cell: the
    // largest size then fills most of it).
    let fit = 1.6 * w.min(h) * 56.0 / 96.0 / 64.0;
    let big = if magnify { px * fit.min(4.0) } else { px };
    if style == CursorStyle::System {
        let side = 0.62 * w.min(h);
        let mut outline = quad("", [side, side * 0.7], env.color("Muted"));
        call(&mut outline, "cornerradius", &[side * 0.08]);
        call(&mut outline, "outline", &[2.0]);
        parts.push(outline);
        let text = m::chooser_system_pointer();
        let lines = super::dialog::wrap_lines(&text, side - 24.0, 16.0);
        let n = lines.len().min(3);
        for (i, line) in lines.iter().take(3).enumerate() {
            let mut words = env.text("", line, 16.0, 600, "Secondary");
            call(&mut words, "maxwidth", &[side - 16.0]);
            call(&mut words, "y", &[(i as f32 - (n as f32 - 1.0) / 2.0) * 22.0]);
            parts.push(words);
        }
    } else {
        let look = env.presentation().look;
        let spec = crate::cursor::Spec {
            style,
            size: big,
            pos: [0.0, 0.0],
            seconds,
            stage: crate::cursor::charge(seconds),
            reduced_motion: seconds == 0.0,
            hit: None,
        };
        if let Some(mut art) = look.pointer(&spec) {
            bind_art(&mut art, look, cx);
            // The art's tip is a third of its cell up and left of its
            // middle (`ddi_theme`'s cursor: the tip at 16 of 96), the art
            // itself a little left of and above it: its middle put in the
            // tile's.
            let cell = big * 96.0 / 56.0;
            call(&mut art, "xy", &[-cell / 3.0 + cell * 0.08, -cell / 3.0 + cell * 0.04]);
            parts.push(art);
        }
    }
    let mut f = super::frame("Cursor", parts);
    f.decoration = true;
    f
}

/// The look's images bound to a pointer art's sprites (as the UI binds
/// the pointer it draws).
fn bind_art(a: &mut ddi_actor::Actor, look: &dyn crate::look::Look, cx: &mut Cx) {
    if let ddi_actor::Kind::Sprite(s) = &mut a.kind
        && let Some(source) = look.image(&a.name)
    {
        let uv = s.custom.unwrap_or(s.states[s.state()].rect);
        let side = (s.size[0] / (uv[2] - uv[0]).abs().max(0.001))
            .max(s.size[1] / (uv[3] - uv[1]).abs().max(0.001));
        s.texture = cx.texture(source, side * 2.0);
    }
    for child in a.children_mut() {
        bind_art(child, look, cx);
    }
}

/// The layout the settings' style plays (Single where it is not one of
/// the game's own).
fn style_layout(s: &Settings) -> Layout {
    Layout::builtin(&s.style).unwrap_or_else(Layout::dance_single)
}

/// The phrase of Single notes a row's tiles show, over two or three beats: for
/// Limit jumps single notes, pairs and a group of three; for Fewer notes
/// notes on the beat, between beats and between those; for No long notes
/// two long notes among taps.
fn phrase(id: &str) -> Vec<Note> {
    const B: i64 = ddi_chart::TICKS_PER_BEAT;
    let tap = |tick: i64, lane: u8| Note::new(Tick(tick), lane, NoteKind::Tap);
    match id {
        // Over two beats, the sixteenths apart enough to read.
        "cut" => vec![
            tap(0, 0),
            tap(B / 4, 1),
            tap(B / 2, 2),
            tap(3 * B / 4, 1),
            tap(B, 3),
            tap(3 * B / 2, 0),
            tap(2 * B, 2),
        ],
        "no_holds" => vec![
            Note::new(
                Tick(0),
                0,
                NoteKind::HoldHead {
                    end: Tick(3 * B / 2),
                },
            ),
            tap(B / 2, 2),
            tap(B, 3),
            tap(3 * B / 2, 1),
            Note::new(Tick(2 * B), 3, NoteKind::HoldHead { end: Tick(3 * B) }),
            tap(5 * B / 2, 0),
        ],
        // A single, a pair, a single, three at once, a single, a pair.
        _ => vec![
            tap(0, 0),
            tap(B / 2, 1),
            tap(B / 2, 2),
            tap(B, 3),
            tap(3 * B / 2, 0),
            tap(3 * B / 2, 1),
            tap(3 * B / 2, 3),
            tap(2 * B, 2),
            tap(5 * B / 2, 0),
            tap(5 * B / 2, 3),
        ],
    }
}

/// A phrase tile's picture (virtual pixels, before a layout shrinks it,
/// which keeps its shape).
const PHRASE_PICTURE: [f32; 2] = [270.0, 380.0];
/// An Arrows tile's and a Note colors tile's.
pub(super) const ARROWS_PICTURE: [f32; 2] = [220.0, 330.0];

/// A lane's binding card's picture (round PX-E): the receptors of
/// `layout` in the player's skin for it, turned as the play turns them,
/// with no notes (one still a layout, its lanes' cards each cutting out
/// its own), and the keys or controls `caps` that play lane `lane`.
fn lane_card(model: &OptionsModel, layout: &ddi_chart::Layout, lane: usize, caps: Vec<crate::keycaps::Keycap>) -> CardPicture {
    const CELL: f32 = 64.0;
    let n = layout.lanes.len().max(1);
    let mut settings = model.settings.clone();
    settings.style = layout.id.clone();
    settings.reverse = false;
    plain_notes(&mut settings);
    let phrase = ddi_engine::demo::Phrase {
        notes: Vec::new(),
        lane: 1.0 / n as f32,
        receptors: 0.5,
        lead: 1.0,
        beat: 1.0,
        period: None,
    };
    let band = settings.field_filter;
    let mut picture = StillPicture::field_alone(settings, phrase, None);
    // A receptor cut out on the card's own ground, as a key's cap beside
    // it: a mark of the lane, not a picture of a play (no backdrop).
    if let Picture::Still(p) = &mut picture {
        p.settings.bg_brightness = 0.0;
        p.settings.field_filter = band;
    }
    let u = |l: usize| l as f32 / n as f32;
    CardPicture::Lane {
        picture,
        natural: [CELL * n as f32, CELL],
        source: format!("lanes.{}", layout.id),
        crop: [u(lane), 0.0, u(lane + 1), 1.0],
        caps,
    }
}

/// The showcase of the notes in `settings`' skin (the Arrows chooser's
/// tiles, Look's home tile), the field alone, `picture` big, on the
/// layout the skin is for (a pump layout for the pump skins' row).
/// Pump arrows' "As above" (round PN): the Arrows skin's own four-panel
/// field playing a phrase, beside the five-panel field it draws turned
/// for each panel playing the same one (the same rows, the same lanes'
/// order; no chart maps the one to the other, so the phrase is the
/// showcase's on both), both the game's renders, a chevron between them.
/// The split gives both fields lanes of one width, so that the notes stand
/// level row for row.
fn borrowed(settings: Settings) -> Picture {
    let [w, h] = ARROWS_PICTURE;
    let pump_w = w * (1.0 - PAIR_GAP - BORROWED_SHARE);
    let Picture::Still(pump) = showcase_in(settings.clone(), true, [pump_w, h]) else {
        unreachable!("a showcase is a still")
    };
    let mut dance = settings;
    dance.style = "dance-single".into();
    dance.reverse = false;
    plain_notes(&mut dance);
    // The same phrase, a lane a quarter of the narrower part: as wide as
    // a fifth of the wider one.
    let mut four = pump.subject.phrase().cloned().unwrap_or_else(|| showcase(4, [w * BORROWED_SHARE, h]));
    four.lane = 0.25;
    let four = StillPicture::phrase_part(dance, four);
    let over: super::chooser::DrawFn = Rc::new(move |env, [pw, _], _cx| {
        // The chevron across the gap, at the picture's middle.
        let gap = pw * PAIR_GAP;
        let x = -pw / 2.0 + pw * BORROWED_SHARE + gap / 2.0;
        let half = gap * 0.42;
        let color = env.color("Secondary");
        let c = vec![super::options_cards_art::arrow("Turned", [x - half, 0.0], [x + half, 0.0], gap * 0.24, color)];
        super::frame("Borrowed", c)
    });
    StillPicture::pair_sharing(four, *pump, BORROWED_SHARE, Some(over))
}

/// The four-panel field's share of "As above"'s width: its lanes as wide
/// as the five-panel field's beside it (4 / 9 of what the gap leaves).
const BORROWED_SHARE: f32 = 4.0 * (1.0 - PAIR_GAP) / 9.0;

pub(super) fn showcase_in(mut settings: Settings, pump: bool, picture: [f32; 2]) -> Picture {
    if pump {
        if !settings.style.starts_with("pump") {
            settings.style = "pump-single".into();
        }
    } else if settings.noteskin_for(&settings.style) != settings.noteskin.as_deref() {
        settings.style = "dance-single".into();
    }
    let lanes = style_layout(&settings).lane_count();
    settings.reverse = false;
    plain_notes(&mut settings);
    StillPicture::field_alone(settings, showcase(lanes, picture), None)
}
const PARAM_PICTURE: [f32; 2] = [300.0, 390.0];

/// The notes an Arrows or Note colors tile shows, for `lanes` lanes on a
/// picture `size` big: the receptors, then a quarter, an eighth, a
/// sixteenth, two triplets, a long note (its head, body and end) and a
/// mine, over three beats, the lanes the picture's width; scrolling up
/// round every four beats where the tile is live.
pub fn showcase(lanes: usize, size: [f32; 2]) -> ddi_engine::demo::Phrase {
    use ddi_engine::demo::{Phrase, PhraseNote};
    const B: i64 = ddi_chart::TICKS_PER_BEAT;
    let n = lanes.max(1);
    let lane = |l: usize| (l % n) as u8;
    let note = |tick: i64, l: usize, end: Option<i64>, mine: bool| PhraseNote {
        tick,
        lane: lane(l),
        end,
        alpha: 1.0,
        mine,
    };
    let notes = vec![
        note(0, 0, None, false),
        note(B / 2, 1, None, false),
        note(3 * B / 4, 2, None, false),
        note(B, 3, None, false),
        note(B, 0, Some(9 * B / 4), false),
        note(4 * B / 3, 1, None, false),
        note(5 * B / 3, 2, None, false),
        note(2 * B, 3, None, true),
        note(5 * B / 2, 1, None, false),
        note(11 * B / 4, 2, None, false),
    ];
    // The lanes filling the width, the receptors just below the top, the
    // three beats down to the bottom.
    let [w, h] = size;
    let share = 1.0 / n as f32;
    let arrow = w * share;
    let receptors = (0.62 * arrow / h).min(0.2);
    let lead = 1.05;
    let beat = ((h / arrow - receptors * h / arrow - lead - 0.55) / 2.75).clamp(0.55, 1.6);
    Phrase {
        notes,
        lane: share,
        receptors,
        lead,
        beat,
        period: Some(4 * B),
    }
}

/// No stretch's tile for the settings a side gives (round PX-A): a phrase
/// of wide jumps on Double, as the game's own transform leaves it, the
/// notes left out faint and the rows it changes outlined, as Limit jumps'
/// tiles are, in the player's skin.
pub(super) fn stretch_phrase(mut settings: Settings) -> Picture {
    const B: i64 = ddi_chart::TICKS_PER_BEAT;
    const PICTURE: [f32; 2] = [400.0, 360.0];
    let tap = |tick: i64, lane: u8| Note::new(Tick(tick), lane, NoteKind::Tap);
    // A jump on one pad, one across the middle, one from end to end, two
    // more across both pads, and single steps between.
    let notes = vec![
        tap(0, 0),
        tap(0, 3),
        tap(B / 2, 2),
        tap(B, 3),
        tap(B, 4),
        tap(3 * B / 2, 5),
        tap(2 * B, 0),
        tap(2 * B, 7),
        tap(5 * B / 2, 6),
        tap(3 * B, 1),
        tap(3 * B, 6),
        tap(7 * B / 2, 2),
        tap(7 * B / 2, 5),
    ];
    let double = Layout::builtin("dance-double").unwrap_or_else(Layout::dance_single);
    let on = settings.transform.no_stretch;
    let cuts = [
        TransformOptions::default(),
        TransformOptions {
            no_stretch: true,
            ..TransformOptions::default()
        },
    ];
    let rows = Rc::new(rows_changed(&notes, &cuts, &double));
    let kept = kept_by(&notes, &cuts[usize::from(on)], &double);
    settings.style = "dance-double".into();
    settings.reverse = false;
    plain_notes(&mut settings);
    let lanes = double.lane_count();
    let phrase = phrase_still(&notes, &kept, lanes, PICTURE);
    let mark = phrase_mark();
    let drawn = phrase.clone();
    let over = Rc::new(move |env: &Env, size: [f32; 2], _: &mut Cx| {
        mark_phrase(env, mark, &drawn, &notes, &kept, &rows, lanes, size)
    }) as super::chooser::DrawFn;
    StillPicture::field_alone(settings, phrase, Some(over))
}

/// How a phrase's tiles mark the rows a choice changes (the maintainer
/// chooses: plan `ui-levels`, section 16).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhraseMark {
    /// One outline round each of those rows' groups as they are in the
    /// original phrase (first lane to last): quiet (`Chooser.Kept`) where
    /// this tile keeps the group as it was, in the accent
    /// (`Chooser.Simplified`) where its choice simplified it.
    Outline,
    /// Everything but those rows darkened.
    Darken,
}

/// The mark the phrases are drawn with: the outlines, one a group, which
/// read more plainly than the darkening over a real skin's notes on a
/// dark ground (pictures of both, 2026-11-29; the maintainer's choice
/// with one outline a group and the accent for what is simplified,
/// 2026-11-30).
pub const PHRASE_MARK: PhraseMark = PhraseMark::Outline;

thread_local! {
    /// The mark drawn, where a test or a picture sets another.
    static MARK: std::cell::Cell<PhraseMark> = const { std::cell::Cell::new(PHRASE_MARK) };
}

/// Draws the phrases with `mark` on this thread from now on (pictures of
/// both for the maintainer, tests).
pub fn set_phrase_mark(mark: PhraseMark) {
    MARK.with(|m| m.set(mark));
}

fn phrase_mark() -> PhraseMark {
    MARK.with(std::cell::Cell::get)
}

/// What the game's own transform keeps of `notes` under `cut` (no turn:
/// the lanes stay), as a play of `layout` would.
fn kept_by(notes: &[Note], cut: &TransformOptions, layout: &Layout) -> Vec<Note> {
    let opts = TransformOptions {
        turn: transform::Turn::Off,
        ..*cut
    };
    transform::apply(notes, layout, &opts, 0).notes
}

/// A row's notes as `(lane, long)`, sorted.
fn row_of(notes: &[Note], tick: Tick) -> Vec<(u8, bool)> {
    let mut v: Vec<(u8, bool)> = notes
        .iter()
        .filter(|n| n.tick == tick)
        .map(|n| (n.lane, n.kind.hold_end().is_some()))
        .collect();
    v.sort_unstable();
    v
}

/// The rows (by tick) some choice of `cuts` changes.
fn rows_changed(notes: &[Note], cuts: &[TransformOptions], layout: &Layout) -> Vec<Tick> {
    let mut ticks: Vec<Tick> = notes.iter().map(|n| n.tick).collect();
    ticks.dedup();
    let kept: Vec<Vec<Note>> = cuts.iter().map(|c| kept_by(notes, c, layout)).collect();
    ticks
        .into_iter()
        .filter(|&t| kept.iter().any(|k| row_of(k, t) != row_of(notes, t)))
        .collect()
}

/// The phrase drawn for a choice that keeps `kept` of `notes`: each note
/// as the skin draws it, those left out faint (a long note made a tap: its
/// body faint under its head), the faint ones first.
pub(super) fn phrase_still(notes: &[Note], kept: &[Note], lanes: usize, [w, h]: [f32; 2]) -> ddi_engine::demo::Phrase {
    use ddi_engine::demo::{Phrase, PhraseNote};
    const FAINT: f32 = 0.22;
    let mut faint = Vec::new();
    let mut bright = Vec::new();
    for n in notes {
        let end = n.kind.hold_end().map(|e| e.0);
        let note = |end, alpha| PhraseNote {
            tick: n.tick.0,
            lane: n.lane,
            end,
            alpha,
            mine: false,
        };
        match kept.iter().find(|k| k.tick == n.tick && k.lane == n.lane) {
            None => faint.push(note(end, FAINT)),
            Some(k) if end.is_some() && k.kind.hold_end().is_none() => {
                faint.push(note(end, FAINT));
                bright.push(note(None, 1.0));
            }
            Some(_) => bright.push(note(end, 1.0)),
        }
    }
    faint.extend(bright);
    let last = notes
        .iter()
        .map(|n| n.kind.hold_end().unwrap_or(n.tick).0)
        .max()
        .unwrap_or(1)
        .max(1) as f32;
    // The lanes the width (an outline's room at each side), the beats
    // down to the picture's end.
    let (lane, receptors, lead) = (0.96 / lanes.max(1) as f32, 0.09, 1.1);
    let arrow = w * lane;
    let beats = last / ddi_chart::TICKS_PER_BEAT as f32;
    let beat = ((h * (1.0 - receptors) - (lead + 0.7) * arrow) / arrow / beats).max(0.5);
    Phrase {
        notes: faint,
        lane,
        receptors,
        lead,
        beat,
        period: None,
    }
}

/// What a phrase's tile shows over its still, `size` across around its
/// middle: under [`PhraseMark::Outline`] one outline round each group of
/// notes some choice changes (quiet where this one keeps it as it is, in
/// the accent where it simplifies it), under [`PhraseMark::Darken`]
/// everything but those rows darkened.
#[allow(clippy::too_many_arguments)]
fn mark_phrase(
    env: &Env,
    mark: PhraseMark,
    phrase: &ddi_engine::demo::Phrase,
    notes: &[Note],
    kept: &[Note],
    rows: &[Tick],
    lanes: usize,
    size: [f32; 2],
) -> ddi_actor::Actor {
    let [arrow, ..] = phrase.place(size, lanes);
    let at = |lane: u8, tick: Tick| {
        let [x, y] = phrase.at(size, lanes, lane, tick.0);
        [x - size[0] / 2.0, y - size[1] / 2.0]
    };
    let mut parts = Vec::new();
    match mark {
        PhraseMark::Outline => {
            // One outline round each group (a row's notes, from its first
            // lane to its last, the lanes between included: a jump reads
            // as one group), as it is in the original phrase; a long
            // note's round its head. Quiet where this tile keeps the group
            // as it was, in the accent where its choice simplified it.
            let kept_color = env.color("Chooser.Kept");
            let simplified = env.color("Chooser.Simplified");
            for &t in rows {
                let original = row_of(notes, t);
                let (Some(first), Some(last)) = (original.first(), original.last()) else {
                    continue;
                };
                let same = row_of(kept, t) == original;
                let color = if same { kept_color } else { simplified };
                let [x0, y] = at(first.0, t);
                let [x1, _] = at(last.0, t);
                let side = arrow * 1.04;
                let (size, width) = ([x1 - x0 + side, side], (arrow * 0.06).max(1.5));
                parts.push(crate::look::outlined("", size, color, arrow * 0.26, width, [(x0 + x1) / 2.0, y]));
            }
        }
        PhraseMark::Darken => {
            // The bands the rows take (a long note's down to its tail),
            // merged, and the darkening around them.
            let half = arrow * 0.62;
            let mut bands: Vec<[f32; 2]> = rows
                .iter()
                .map(|&t| {
                    let y = at(0, t)[1];
                    let tail = notes
                        .iter()
                        .filter(|n| n.tick == t)
                        .filter_map(|n| n.kind.hold_end())
                        .map(|e| at(0, e)[1])
                        .fold(y, f32::max);
                    [y - half, tail + half]
                })
                .collect();
            bands.sort_by(|a, b| a[0].total_cmp(&b[0]));
            let mut merged: Vec<[f32; 2]> = Vec::new();
            for b in bands {
                match merged.last_mut() {
                    Some(m) if b[0] <= m[1] => m[1] = m[1].max(b[1]),
                    _ => merged.push(b),
                }
            }
            let [w, h] = size;
            let mut from = -h / 2.0;
            let dim = [0.0, 0.0, 0.0, 0.62];
            for [a, b] in merged
                .into_iter()
                .chain(std::iter::once([h / 2.0, h / 2.0]))
            {
                let (a, b) = (a.max(-h / 2.0), b.min(h / 2.0));
                if a > from {
                    let mut q = quad("", [w, a - from], dim);
                    call(&mut q, "xy", &[0.0, (from + a) / 2.0]);
                    parts.push(q);
                }
                from = from.max(b);
            }
        }
    }
    let mut f = super::frame("Mark", parts);
    f.decoration = true;
    f
}

/// DDI's judgment words as `words` shows them, in their tiers' colors as
/// the play draws them: the best word, each tier's early and late words
/// side by side, then the miss's.
fn draw_words(env: &Env, words: ddi_l10n::judgments::Words, size: [f32; 2]) -> ddi_actor::Actor {
    use ddi_engine::rules::colors::DDI;
    use ddi_l10n::judgments::{Word, Words};
    let base = ddi_engine::rules::presets::ddi().names;
    let language = match words {
        Words::English => None,
        Words::Game => Some(ddi_l10n::current()),
        Words::In(l) => Some(l),
    };
    let names = language
        .and_then(|l| {
            base.shown(|tier, late| {
                let w = match (tier, late) {
                    (0, _) => Word::W0,
                    (1..=5, false) => Word::Early(tier),
                    (1..=5, true) => Word::Late(tier),
                    (6, _) => Word::Miss,
                    (7, _) => Word::Boo,
                    (8, _) => Word::Held,
                    _ => Word::Dropped,
                };
                Some(ddi_l10n::in_language(l, || String::from(w.message())))
            })
        })
        .unwrap_or_else(|| base.clone());
    let best = names
        .w0
        .as_ref()
        .map_or_else(|| names.tiers[0].clone(), |(inside, _)| inside.clone());
    let early = names.early.clone().unwrap_or_else(|| names.tiers.clone());
    let [w, h] = size;
    let line = ((h - 16.0) / 7.0).min(44.0);
    // As large as the line allows, smaller where a word would not fit
    // its half of the tile (one size for the whole tile).
    let widest = early
        .iter()
        .chain(names.tiers.iter())
        .map(|w| crate::look::mono_width(w, 10.0) / 10.0)
        .fold(0.0f32, f32::max)
        .max(0.1);
    let font = (line * 0.62).min(24.0).min((w / 2.0 - 12.0) / widest);
    let mut parts = Vec::new();
    let mut put = |text: &str, color: [f32; 4], x: f32, y: f32, room: f32| {
        let mut t = env.text("", &ddi_l10n::UiText::data(text), font, 800, "Text");
        call(&mut t, "diffuse", &color);
        crate::look::ellipsized(&mut t, room);
        call(&mut t, "xy", &[x, y]);
        parts.push(t);
    };
    let y0 = -h / 2.0 + 8.0 + line / 2.0;
    put(&best, DDI.w0, 0.0, y0, w - 16.0);
    for i in 0..5 {
        let y = y0 + (i + 1) as f32 * line;
        let color = DDI.tiers[i];
        put(&early[i], color, -w / 4.0 + 2.0, y, w / 2.0 - 10.0);
        put(&names.tiers[i], color, w / 4.0 - 2.0, y, w / 2.0 - 10.0);
    }
    put(
        &names.tiers[5],
        DDI.tiers[5],
        0.0,
        y0 + 6.0 * line,
        w - 16.0,
    );
    let mut f = super::frame("Words", parts);
    f.decoration = true;
    f
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dev_widgets::FoldFn;
    use crate::look::Plain;

    /// Under Outline, one outline a group some choice changes, from its
    /// first lane to its last: quiet where the tile keeps it, in the
    /// accent where its choice simplified it (the maintainer's request,
    /// 2026-11-30).
    #[test]
    fn the_outline_is_one_a_group_in_the_accent_where_simplified() {
        use ddi_engine::transform::AtOnce;
        let fold: FoldFn = Rc::new(|s: &str| s.to_string());
        let env = Env::new(Rc::new(Plain), fold);
        let notes = phrase("at_once");
        let cut = |at_once| TransformOptions {
            at_once,
            ..TransformOptions::default()
        };
        let cuts = [cut(AtOnce::Any), cut(AtOnce::Two), cut(AtOnce::One)];
        let single = Layout::dance_single();
        let rows = rows_changed(&notes, &cuts, &single);
        assert_eq!(rows.len(), 3, "the two pairs and the three at once");
        let size = PHRASE_PICTURE;
        let rings = |c: &TransformOptions| {
            let kept = kept_by(&notes, c, &single);
            let phrase = phrase_still(&notes, &kept, 4, PHRASE_PICTURE);
            let mark = mark_phrase(
                &env,
                PhraseMark::Outline,
                &phrase,
                &notes,
                &kept,
                &rows,
                4,
                size,
            );
            let arrow = phrase.place(size, 4)[0];
            mark.children()
                .iter()
                .map(|r| {
                    let lanes = ((r.size()[0] - arrow * 1.04) / arrow).round() as usize + 1;
                    (lanes, r.current().diffuse())
                })
                .collect::<Vec<_>>()
        };
        let (quiet, accent) = (env.color("Chooser.Kept"), env.color("Chooser.Simplified"));
        // Off keeps every group: three outlines, quiet; the three at once
        // (lanes 0, 1 and 3) one outline four lanes wide.
        let off = rings(&cuts[0]);
        assert_eq!(off.len(), 3);
        assert!(off.iter().all(|(_, c)| *c == quiet));
        assert!(off.iter().any(|(n, _)| *n == 4));
        // Pairs: only the three at once simplified.
        let two = rings(&cuts[1]);
        assert_eq!(two.iter().filter(|(_, c)| *c == accent).count(), 1);
        // One at a time: every group simplified.
        assert!(rings(&cuts[2]).iter().all(|(_, c)| *c == accent));
    }
}
