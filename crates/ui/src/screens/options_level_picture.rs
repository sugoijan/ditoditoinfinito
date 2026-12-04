//! Show advanced settings' picture (round PX-J, `docs/plans/ui-levels.md`
//! section 35): the same section of Settings, Gameplay, drawn small by
//! Settings' own cards code over the default settings at each level: Off
//! (Basic) its few cards in plain words, On (Advanced) the same cards among
//! many, in the genre's words. One card, Fewer notes, which Advanced calls
//! Notes, is outlined in both, so the renamed row is seen at once. A child
//! module of `options` (it lays an `OptionsScreen` out itself).

use std::cell::RefCell;

use ddi_actor::Actor;

use super::{OptionsScreen, Places, View};
use crate::look::{call, quad};
use crate::screen::Cx;
use crate::screens::Env;
use crate::screens::frame;
use crate::state::settings::{Level, Settings};

/// The section drawn, and the row outlined in it.
const SECTION: &str = "Gameplay";
const RENAMED: &str = "cut";
/// The cards' area as Settings lays it out at 1280×720 (three columns).
const AREA_W: f32 = 660.0;
/// Kept for the session: the last few pictures, by what they show.
const KEPT: usize = 4;

type Key = (bool, &'static str, super::super::data::Platform, u32, u32);

thread_local! {
    static PICTURES: RefCell<Vec<(Key, Actor)>> = const { RefCell::new(Vec::new()) };
}

/// The picture `size` large around its middle: Gameplay's cards at
/// Advanced where `advanced`, else at Basic.
pub(crate) fn level_cards(env: &Env, [w, h]: [f32; 2], advanced: bool, cx: &mut Cx) -> Actor {
    let key: Key = (
        advanced,
        ddi_l10n::current().tag,
        env.platform,
        w.to_bits(),
        h.to_bits(),
    );
    if let Some(a) = PICTURES.with_borrow(|p| p.iter().find(|(k, _)| *k == key).map(|(_, a)| a.clone())) {
        return a;
    }
    let a = draw(env, [w, h], advanced, cx);
    PICTURES.with_borrow_mut(|p| {
        if p.len() >= KEPT {
            p.remove(0);
        }
        p.push((key, a.clone()));
    });
    a
}

fn draw(env: &Env, [w, h]: [f32; 2], advanced: bool, cx: &mut Cx) -> Actor {
    let level = if advanced { Level::Advanced } else { Level::Basic };
    let settings = Settings {
        level,
        ..Settings::default()
    };
    let world = super::super::options_model::World {
        platform: env.platform,
        ..Default::default()
    };
    let model = super::super::options_model::OptionsModel::transient(settings, world);
    let data = model.data_at(level);
    let Some(section) = data.sections.iter().position(|s| s.id == SECTION) else {
        return frame("LevelCards", Vec::new());
    };
    let focus = data.sections[section]
        .options
        .iter()
        .position(|o| o.id == RENAMED)
        .unwrap_or(0);
    // The crop: the area's width, as tall as the picture's shape asks.
    let crop_h = AREA_W * h / w;
    let mut screen = OptionsScreen::new(env.clone(), data, None);
    screen.view = View::Section;
    screen.section = section;
    screen.focus = focus;
    screen.places = Places {
        screen: [1280.0, 720.0],
        zoom: 1.0,
        compact: false,
        rows: [0.0, 0.0, AREA_W, crop_h],
        ..Places::default()
    };
    screen.make_pictures();
    let grid = screen.grid();
    // Scrolled so the renamed card shows whole, its section's top kept
    // where it can be.
    if let Some(Some(p)) = grid.places.get(focus) {
        let bottom = p.at[1] + p.size[1] + 12.0;
        screen.scroll = (bottom - crop_h).max(0.0);
    }
    let mut cards = screen.cards_actor(cx);
    let mut parts = Vec::new();
    if let Some(Some(p)) = grid.places.get(focus) {
        let mut ring = quad("Renamed", [p.size[0] + 8.0, p.size[1] + 8.0], env.color("Accent"));
        call(&mut ring, "cornerradius", &[14.0]);
        call(&mut ring, "outline", &[3.0]);
        call(
            &mut ring,
            "xy",
            &[p.at[0] + p.size[0] / 2.0, p.at[1] + p.size[1] / 2.0 - screen.scroll],
        );
        parts.push(ring);
    }
    // Its own names (no card of the screen it is drawn in found in it),
    // and nothing in it hit.
    prefix(&mut cards, "Level.");
    let mut all = vec![cards];
    all.extend(parts);
    let mut inner = frame("LevelCards.Area", all);
    call(&mut inner, "xy", &[-AREA_W / 2.0, -crop_h / 2.0]);
    let mut f = frame("LevelCards", vec![inner]);
    f.clip = Some([-AREA_W / 2.0, -crop_h / 2.0, AREA_W / 2.0, crop_h / 2.0]);
    call(&mut f, "zoom", &[w / AREA_W]);
    f.decoration = true;
    f
}

/// Every actor under `a` named again with `prefix` before its name.
fn prefix(a: &mut Actor, prefix_with: &str) {
    if !a.name.is_empty() {
        a.name = format!("{prefix_with}{}", a.name);
    }
    a.decoration = true;
    for c in a.children_mut() {
        prefix(c, prefix_with);
    }
}
