//! Settings' home (plan `ui-levels`, section 21, round ST1): the
//! root of the tree, a screen of its own under the shared bars.
//!
//! - **The find field** at the top finds a setting by its name as it is
//!   typed: by its label in the language shown, in both its wordings (the
//!   plain one and `.advanced`), and by its section's and group's names,
//!   folded as song select's search folds (`ddi_library::search`). Each
//!   result says its section and group and its value now; a setting shown
//!   in a second place is listed once, in its home. At Basic an Advanced
//!   one is listed with a quiet mark, and opening it shows that row in its
//!   section for the rest of the visit (`OptionsModel::reveal`).
//! - **A tile a section**: its name, a line of what is in it, a current
//!   value where it has one, and how many of its settings differ from
//!   their defaults where any do; then **the level's tile**, the same
//!   setting as General's "Show advanced settings", with the count of
//!   those hidden that are changed; then a shell's own sections.
//! - **Keys**: the arrows and W A S D move in the grid, Enter (or a
//!   confirm, a tap) opens a section, `/` starts typing in the find field,
//!   Down from it reaches its results, Back leaves Settings. Inside a
//!   section Back comes back here, on that section's tile; the web keeps a
//!   history entry for the section (`Screen::back_steps`).
//!
//! It opens with the section last visited focused ([`remember`]: kept for
//! the session on the thread, both shells).

use std::cell::RefCell;
use std::rc::Rc;

use ddi_actor::{Actor, Kind};
use ddi_l10n::msg::{common, options as m};

use super::super::Env;
use super::super::data::{Findable, OptionsData};
use super::super::{footer, frame, ground, left, right};
use super::{LEVEL_ITEM, OptionsCall, OptionsScreen, View};
use crate::gesture::Gesture;
use crate::hit;
use crate::look::{self, Spec, call, quad_at};
use crate::nav::{Focusable, MenuAction};
use crate::request::{EnterKey, InputHints, InputMode};
use crate::screen::{Cx, Handled, Input};
use crate::state::settings::Level;
use crate::widgets::field::{FieldEvent, SearchField};
use ddi_engine::MenuInput as HintAction;

thread_local! {
    /// The section last visited, by id: the home opens on its tile.
    static LAST: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// The section last visited ([`remember`]), by id.
pub fn last_section() -> Option<String> {
    LAST.with_borrow(Clone::clone)
}

/// No section visited yet (a test's fresh start).
pub fn forget_last_section() {
    LAST.with_borrow_mut(|l| *l = None);
}

/// Section `id` visited: the home's next opening focuses it.
pub(super) fn remember(id: Option<&str>) {
    if let Some(id) = id {
        LAST.with_borrow_mut(|l| *l = Some(id.to_string()));
    }
}

/// A row of the find's results, its frame's height.
const FOUND_ROW: f32 = 58.0;
const FOUND_GAP: f32 = 4.0;
/// The tiles' gap.
const GAP: f32 = 16.0;
/// How long a tile's line of what is in it may run, in lines.
const ABOUT_LINES: usize = 2;

/// Where the home's parts go, in the screen's own pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct HomePlaces {
    /// The find field, `[x, y, w, h]`.
    find: [f32; 4],
    /// The tiles' (or the results') area, `[x, y, w, h]`.
    area: [f32; 4],
    cols: usize,
    /// A tile's size.
    tile: [f32; 2],
}

/// The home's state.
pub(super) struct Home {
    /// The focused tile: a section by its place, then the level's, then a
    /// shell's own sections after the tree's.
    pub(super) tile: usize,
    find: SearchField,
    query: String,
    /// What the query found: places in the index, in the order shown.
    found: Vec<usize>,
    /// The focused result.
    found_focus: usize,
    found_scroll: f32,
    /// How far the tiles are scrolled (where they do not fit).
    scroll: f32,
    /// Every row as the find looks for it, made once typed into.
    pub(super) index: Option<Rc<[Findable]>>,
    /// Each of [`Home::index`]'s rows' names and places, folded as the
    /// find matches them (made with it, as song select keeps its songs').
    pub(super) folded: Option<Rc<[(String, String)]>>,
    pub(super) places: HomePlaces,
}

impl Home {
    pub(super) fn new(env: &super::Env) -> Home {
        let mut find = SearchField::new("Find", &m::find_placeholder(), [0.0, 0.0], [10.0, 10.0]);
        find.look = env.look.clone();
        find.hints = InputHints {
            mode: InputMode::Search,
            enter: EnterKey::Search,
            max_chars: Some(60),
        };
        Home {
            tile: 0,
            find,
            query: String::new(),
            found: Vec::new(),
            found_focus: 0,
            found_scroll: 0.0,
            scroll: 0.0,
            index: None,
            folded: None,
            places: HomePlaces::default(),
        }
    }
}

/// A tile's name: `Tile3`.
fn tile_name(i: usize) -> String {
    format!("Tile{i}")
}

/// The tile a target is on, by its frame's name.
fn tile_of(t: &hit::Target) -> Option<usize> {
    t.chain
        .iter()
        .find_map(|n| n.strip_prefix("Tile")?.split('.').next()?.parse().ok())
}

/// The result a target is on.
fn found_of(t: &hit::Target) -> Option<usize> {
    t.chain
        .iter()
        .find_map(|n| n.strip_prefix("Found")?.split('.').next()?.parse().ok())
}

/// The home's places on a screen of `screen` with `n` tiles.
fn home_places(env: &Env, [w, h]: [f32; 2], compact: bool, n: usize) -> HomePlaces {
    let n = n.max(1);
    if !compact {
        let m = env.metric("Margin", 32.0);
        let cw = w - 2.0 * m;
        let top = 84.0;
        let find = [m, top, cw.min(640.0), 44.0];
        let area_y = top + 44.0 + 20.0;
        let area_h = h - env.metric("Footer.Height", 40.0) - 16.0 - area_y;
        let cols = 4;
        let rows = n.div_ceil(cols);
        let tile_w = (cw - GAP * (cols - 1) as f32) / cols as f32;
        let tile_h = ((area_h - GAP * (rows.saturating_sub(1)) as f32) / rows as f32)
            .clamp(120.0, 180.0);
        HomePlaces {
            find,
            area: [m, area_y, cw, area_h],
            cols,
            tile: [tile_w, tile_h],
        }
    } else {
        let m = 12.0;
        let top = 50.0;
        let find = [m, top, w - 2.0 * m, 40.0];
        let area_y = top + 40.0 + 12.0;
        let cols = if w >= h { 2 } else { 1 };
        let tile_w = (w - 2.0 * m - GAP * (cols - 1) as f32) / cols as f32;
        HomePlaces {
            find,
            area: [m, area_y, w - 2.0 * m, h - area_y - m],
            cols,
            tile: [tile_w, 96.0],
        }
    }
}

/// A home tile's picture's size where its height `th` has room for one.
fn picture_size(th: f32) -> Option<[f32; 2]> {
    (th >= 110.0).then(|| [((th - 52.0) * 0.66).floor(), th - 52.0])
}

impl OptionsScreen {
    /// The home focused on the section last visited.
    pub(super) fn on_last_section(mut self) -> Self {
        if let Some(i) = last_section().and_then(|id| self.section_index(&id)) {
            self.home.tile = i;
        }
        self
    }

    /// The tiles: the sections', then the level's where the shell keeps
    /// the settings.
    fn tiles(&self) -> usize {
        self.data.sections.len() + usize::from(self.has_level_tile())
    }

    fn has_level_tile(&self) -> bool {
        self.shell.is_some()
    }

    /// The level's tile's place.
    fn level_tile(&self) -> Option<usize> {
        self.has_level_tile().then_some(self.data.sections.len())
    }

    /// The home's places for the screen.
    pub(super) fn place_home(&mut self, screen: [f32; 2], compact: bool) {
        self.home.places = home_places(&self.env, screen, compact, self.tiles());
    }

    /// The size of the home's tiles' pictures on a screen of `vp`; `None`
    /// where the tiles have no room for one (a phone's). The level's tile
    /// counted as Settings has it.
    pub(super) fn home_picture_size(
        &self,
        vp: ddi_actor::screen::VirtualScreen,
    ) -> Option<[f32; 2]> {
        let (size, _, compact) = super::super::compact_fit(&self.env, vp);
        picture_size(home_places(&self.env, size, compact, self.data.sections.len() + 1).tile[1])
    }

    /// The images files give the home's drawings on a screen of `vp`,
    /// at the sides they are asked for (round VF, `Planner::images`).
    pub(super) fn home_images(&self, vp: ddi_actor::screen::VirtualScreen) -> Vec<(String, f32)> {
        self.home_picture_size(vp).map_or_else(Vec::new, |p| {
            super::super::options_home_art::images(&self.env, p)
        })
    }

    /// The home's tree: the bars, the find field and the tiles (or what
    /// the find found).
    pub(super) fn build_home(&mut self, cx: &mut Cx) -> Actor {
        let env = self.env.clone();
        let p = self.places;
        let screen = p.screen;
        let mut children = vec![ground(&env, screen)];
        children.extend(self.find_parts());
        children.push(self.home_area(cx));
        children.extend(self.bars(cx, [200.0, 92.0]));
        if !p.compact {
            let (section, open, find) = (m::hint_section(), m::hint_open(), m::hint_find());
            let (back, more, calibrate) = (common::back(), common::more(), common::calibrate());
            let links = [
                ("Link.Back", back.as_str()),
                ("Link.Calibrate", calibrate.as_str()),
            ];
            let f = footer(
                &env,
                screen,
                &[
                    (&["↑", "↓", "←", "→"], section.as_str()),
                    (&["ENTER"], open.as_str()),
                    (&["/"], find.as_str()),
                    (&["ESC"], back.as_str()),
                ],
                &[
                    (
                        &[
                            HintAction::Up,
                            HintAction::Down,
                            HintAction::Left,
                            HintAction::Right,
                        ],
                        section.as_str(),
                    ),
                    (&[HintAction::Confirm], open.as_str()),
                    (&[HintAction::More], more.as_str()),
                    (&[HintAction::Back], back.as_str()),
                ],
                "",
                if self.can_calibrate() {
                    &links
                } else {
                    &links[..1]
                },
                cx,
            );
            children.push(f);
        }
        children.push(super::super::more_button(&env, [screen[0] - 44.0, 28.0]));
        let mut root = Actor::new(Kind::Frame(children));
        Self::home_transitions(&mut root, &env);
        if p.zoom != 1.0 {
            call(&mut root, "zoom", &[p.zoom]);
        }
        root
    }

    /// The home's parts' transitions: the bars as every screen's with
    /// them, the field and the tiles from the right as a section's rows.
    fn home_transitions(root: &mut Actor, env: &super::Env) {
        super::super::transitions(root, env, &HOME_PARTS);
    }

    /// The find field, and its Clear inside its right end while it holds
    /// something.
    fn find_parts(&mut self) -> Vec<Actor> {
        let env = self.env.clone();
        let [fx, fy, fw, fh] = self.home.places.find;
        // In the language now (built again on a change of language).
        self.home.find.hint = m::find_placeholder().into();
        self.home.find.centre = [fx + fw / 2.0, fy + fh / 2.0];
        self.home.find.size = [fw, fh];
        let field = self.home.find.build(&*env.look);
        let mut clear = env.component(
            "Search.Clear",
            "Button",
            &Spec::new([28.0, 28.0], "×"),
            "FindClear",
            [fx + fw - 21.0, fy + fh / 2.0],
        );
        clear.visible = !self.home.query.is_empty();
        vec![field, clear]
    }

    /// The tiles, or what the find found, clipped to their area.
    fn home_area(&mut self, cx: &mut Cx) -> Actor {
        let [x, y, w, h] = self.home.places.area;
        let inner = if self.home.query.trim().is_empty() {
            self.tiles_actor(cx)
        } else {
            self.found_actor()
        };
        let mut clip = frame("HomeArea", vec![inner]);
        clip.clip = Some(look::ring_clip([w, h]));
        call(&mut clip, "xy", &[x, y]);
        clip
    }

    /// Where tile `i` is in the area's frame (its top left).
    fn tile_at(&self, i: usize) -> [f32; 2] {
        let pl = &self.home.places;
        let (r, c) = (i / pl.cols, i % pl.cols);
        [
            c as f32 * (pl.tile[0] + GAP),
            r as f32 * (pl.tile[1] + GAP),
        ]
    }

    /// How tall the tiles are together.
    fn tiles_height(&self) -> f32 {
        let pl = &self.home.places;
        let rows = self.tiles().div_ceil(pl.cols.max(1));
        rows as f32 * (pl.tile[1] + GAP) - GAP
    }

    /// The tiles, scrolled so the focused one shows.
    fn tiles_actor(&mut self, cx: &mut Cx) -> Actor {
        let env = self.env.clone();
        let [tw, th] = self.home.places.tile;
        let h = self.home.places.area[3];
        // The focused tile in view.
        let [_, ty] = self.tile_at(self.home.tile.min(self.tiles().saturating_sub(1)));
        let max = (self.tiles_height() - h).max(0.0);
        self.home.scroll = super::super::scroll_showing(self.home.scroll, ty, ty + th, h, max);
        let mut tiles = Vec::new();
        for (i, s) in self.data.sections.iter().enumerate() {
            let count = (s.changed > 0).then(|| String::from(m::home_changed(s.changed)));
            tiles.push(self.tile(
                &env,
                i,
                [tw, th],
                &s.name,
                &s.about,
                &s.glance,
                count.as_deref(),
                cx,
            ));
        }
        if let Some(i) = self.level_tile() {
            let on = self.data.level == Level::Advanced;
            let value: String = if on { common::on() } else { common::off() }.into();
            let hidden = self.data.hidden_changed;
            let count = (!on && hidden > 0).then(|| String::from(m::home_hidden_changed(hidden)));
            tiles.push(self.tile(
                &env,
                i,
                [tw, th],
                &m::show_advanced(),
                "",
                &value,
                count.as_deref(),
                cx,
            ));
        }
        let mut f = frame("Tiles", tiles);
        call(&mut f, "y", &[-self.home.scroll]);
        f
    }

    /// Tile `i`: its plate, its name, its value now (where it has one),
    /// what is in it, and its count.
    #[allow(clippy::too_many_arguments)]
    fn tile(
        &self,
        env: &super::Env,
        i: usize,
        size: [f32; 2],
        name: &str,
        about: &str,
        glance: &str,
        count: Option<&str>,
        cx: &mut Cx,
    ) -> Actor {
        let [tw, th] = size;
        let name_id = tile_name(i);
        // A picture of a choice where it has one (Mock G: Look's arrows),
        // at its right under its value, in from its edges.
        let picture_w = picture_size(th).map_or(0.0, |[w, _]| w);
        let picture = picture_size(th)
            .and_then(|size| self.home_picture(i, size, [tw - 14.0 - picture_w / 2.0, 42.0 + (th - 52.0) / 2.0], cx));
        let text_w = if picture.is_some() { tw - 32.0 - picture_w - 12.0 } else { tw - 32.0 };
        let mut plate = env.component(
            "Options.Tile",
            "Panel",
            &Spec::new([tw, th], ""),
            &format!("{name_id}.Plate"),
            [0.0, 0.0],
        );
        // The look's own title is the name's below.
        crate::widgets::set_text(&mut plate, "Title", "");
        let hit = quad_at(
            &format!("{name_id}.Hit"),
            [tw, th],
            [0.0, 0.0, 0.0, 0.004],
            [tw / 2.0, th / 2.0],
        );
        let compact = th < 110.0;
        let mut c = vec![hit, plate];
        let name_size = if compact { 18.0 } else { 20.0 };
        let mut t = env.text(&format!("{name_id}.Name"), name, name_size, 700, "Text");
        // The value's room: as wide as it is, at most two fifths.
        let glance_w = if glance.is_empty() {
            0.0
        } else {
            (crate::look::mono_width(glance, 14.0) + 8.0).min(tw * 0.4)
        };
        call(&mut t, "maxwidth", &[tw - 32.0 - glance_w]);
        super::ellipsize(&mut t);
        c.push(left(t, 16.0, 26.0));
        if !glance.is_empty() {
            let mut g = env.text(&format!("{name_id}.Value"), glance, 14.0, 600, "Accent");
            call(&mut g, "maxwidth", &[glance_w]);
            super::ellipsize(&mut g);
            c.push(right(g, tw - 16.0, 26.0));
        }
        let room = if compact { 1 } else { ABOUT_LINES };
        let lines = super::super::dialog::wrap_lines_at_most(about, text_w, 13.0, room);
        for (j, l) in lines.iter().enumerate() {
            let mut a = env.text(&format!("{name_id}.About{j}"), l, 13.0, 400, "Muted");
            call(&mut a, "maxwidth", &[text_w]);
            c.push(left(a, 16.0, 52.0 + j as f32 * 17.0));
        }
        if let Some(count) = count {
            let mut n = env.text(&format!("{name_id}.Changed"), count, 12.0, 600, "Accent");
            call(&mut n, "maxwidth", &[text_w]);
            c.push(left(n, 16.0, th - 18.0));
        }
        if let Some(p) = picture {
            c.push(p);
        }
        let mut a = frame(&name_id, c);
        let [x, y] = self.tile_at(i);
        call(&mut a, "xy", &[x, y]);
        a
    }

    /// What the find found, a row each (its name, where it is, its value
    /// now, a quiet mark on an Advanced one at Basic), or the one line
    /// saying nothing was.
    fn found_actor(&mut self) -> Actor {
        let env = self.env.clone();
        let [_, _, w, h] = self.home.places.area;
        let Some(index) = self.home.index.clone() else {
            return frame("Found", Vec::new());
        };
        if self.home.found.is_empty() {
            let t = env.text("Found.None", &m::find_none(), 15.0, 400, "Muted");
            return frame("Found", vec![left(t, 16.0, 20.0)]);
        }
        // The focused one in view.
        let top = self.home.found_focus as f32 * (FOUND_ROW + FOUND_GAP);
        let total = self.home.found.len() as f32 * (FOUND_ROW + FOUND_GAP) - FOUND_GAP;
        let max = (total - h).max(0.0);
        self.home.found_scroll =
            super::super::scroll_showing(self.home.found_scroll, top, top + FOUND_ROW, h, max);
        let basic = self.data.level == Level::Basic;
        let mut rows = Vec::new();
        for (j, &k) in self.home.found.iter().enumerate() {
            let f = &index[k];
            let name = format!("Found{j}");
            let mut row = env.component(
                "Options.Row",
                "List.Row",
                &Spec::new([w, FOUND_ROW], &f.label),
                &name,
                [0.0, j as f32 * (FOUND_ROW + FOUND_GAP)],
            );
            crate::widgets::set_text(&mut row, "Label", "");
            crate::widgets::set_text(&mut row, "Title", "");
            let mut c = Vec::new();
            let value_w = (w * 0.35).min(260.0);
            let mut label = env.text(&format!("{name}.Label"), &f.label, 16.0, 600, "Text");
            call(&mut label, "maxwidth", &[w - 48.0 - value_w]);
            super::ellipsize(&mut label);
            c.push(left(label, 16.0, 19.0));
            let where_ = m::find_where(f.section_name.as_str(), f.group.as_str());
            let mut wh = env.text(&format!("{name}.Where"), &where_, 12.0, 400, "Muted");
            call(&mut wh, "maxwidth", &[w - 48.0 - value_w]);
            super::ellipsize(&mut wh);
            c.push(left(wh, 16.0, 41.0));
            if !f.value.is_empty() {
                let mut v = env.text(&format!("{name}.Value"), &f.value, 14.0, 600, "Secondary");
                call(&mut v, "maxwidth", &[value_w]);
                super::ellipsize(&mut v);
                c.push(right(v, w - 16.0, 19.0));
            }
            if basic && f.level == Level::Advanced {
                let a = env.text(&format!("{name}.Advanced"), &m::find_advanced(), 11.0, 600, "Faint");
                c.push(right(a, w - 16.0, 41.0));
            }
            if let Kind::Frame(children) = &mut row.kind {
                children.extend(c);
            }
            crate::widgets::play(
                &mut row,
                if j == self.home.found_focus {
                    "Select"
                } else {
                    "Deselect"
                },
            );
            row.finish_tweening();
            rows.push(row);
        }
        let mut f = frame("Found", rows);
        call(&mut f, "y", &[-self.home.found_scroll]);
        f
    }

    /// The home's area and field built again in place (a key moved the
    /// focus, the find found anew, new rows).
    pub(super) fn home_refresh(&mut self, root: &mut Actor, cx: &mut Cx) {
        if self.view != View::Home {
            return;
        }
        let fresh = self.home_area(cx);
        if let Some(r) = hit::find_mut(root, "HomeArea") {
            super::super::refill(r, fresh);
        }
        if let Some(c) = hit::find_mut(root, "FindClear") {
            c.visible = !self.home.query.is_empty();
        }
        self.show_saved(root);
        self.publish();
    }

    /// The other view built in the same screen: the bars stay as they are
    /// (in motion or at rest, as between two screens with them), only what
    /// is in them changing at once; the new view's parts come in.
    pub(super) fn swap_view(&mut self, root: &mut Actor, cx: &mut Cx) {
        let left_s = root.tween_time_left();
        let old = std::mem::replace(root, self.build_tree(cx));
        if self.view == View::Section {
            self.attach_texture(root, cx);
            self.refresh(root, cx);
        } else {
            self.show_saved(root);
            self.publish();
        }
        self.told = None;
        if cx.holding() {
            super::super::relaid(root, left_s, cx);
            return;
        }
        let (Kind::Frame(mut old), Kind::Frame(now)) = (old.kind, &mut root.kind) else {
            return;
        };
        for name in BARS {
            let Some(at) = old.iter().position(|c| c.name == name) else {
                continue;
            };
            let mut kept = old.remove(at);
            if let Some(fresh) = now.iter_mut().find(|c| c.name == name) {
                kept.visible = fresh.visible;
                kept.kind = std::mem::replace(&mut fresh.kind, Kind::Frame(Vec::new()));
                *fresh = kept;
            }
        }
        let mut problems = ddi_actor::Problems::default();
        let parts: &[&str] = match self.view {
            View::Home => &["Find", "FindClear", "HomeArea"],
            View::Section => &["Description", "Sections", "RowsClip"],
        };
        for c in now.iter_mut().filter(|c| parts.contains(&c.name.as_str())) {
            c.play("On", &mut problems);
        }
    }

    /// Section `i` opened from the home, on row `row` (else its first).
    pub(super) fn enter_section(
        &mut self,
        i: usize,
        row: Option<usize>,
        root: &mut Actor,
        cx: &mut Cx,
    ) {
        if i >= self.data.sections.len() {
            return;
        }
        if self.home.find.typing() {
            self.home.find.stop(root, cx);
        }
        self.view = View::Section;
        self.section = i;
        self.home.tile = i;
        remember(self.data.sections.get(i).map(|s| s.id.as_str()));
        self.focus = row.unwrap_or(0);
        self.scroll = 0.0;
        self.tabs_follow = true;
        self.rail_follow = true;
        self.make_pictures();
        self.pics_dirty = true;
        self.swap_view(root, cx);
        cx.focus("RowsClip");
    }

    /// Back from a section: the home, on that section's tile (or, with a
    /// find typed, on its results).
    pub(super) fn go_home(&mut self, root: &mut Actor, cx: &mut Cx) {
        self.view = View::Home;
        self.home.tile = self.section;
        self.preview_open = false;
        // The cards' stills given up: the home shows none.
        self.pics_dirty = true;
        self.swap_view(root, cx);
        if !self.home.query.trim().is_empty() && !self.home.found.is_empty() {
            cx.focus("FoundList");
        } else {
            cx.focus(tile_name(self.home.tile));
        }
        self.publish();
    }

    /// The find's index, made where it is not yet: the shell's (both
    /// wordings, every row), else the rows shown.
    fn ensure_index(&mut self, cx: &mut Cx) {
        if self.home.index.is_some() {
            return;
        }
        let made = self
            .shell
            .clone()
            .and_then(|s| s(OptionsCall::Index, cx))
            .and_then(|d| d.index);
        let index = made.unwrap_or_else(|| local_index(&self.data));
        let fold = |s: &str| (self.env.fold)(s);
        let folded = index
            .iter()
            .map(|f| {
                let names = ddi_library::search::haystack(
                    [f.label.as_str(), f.other_label.as_str()],
                    [],
                    &fold,
                );
                let wh = ddi_library::search::haystack(
                    [f.section_name.as_str(), f.group.as_str(), f.other_names.as_str()],
                    [],
                    &fold,
                );
                (names, wh)
            })
            .collect();
        self.home.folded = Some(folded);
        self.home.index = Some(index);
    }

    /// What the query finds now: those whose name matches first, then
    /// those matched by their section's or group's.
    fn find_now(&mut self, cx: &mut Cx) {
        let text = self.home.query.clone();
        if text.trim().is_empty() {
            self.home.found.clear();
            return;
        }
        self.ensure_index(cx);
        let folded = self.home.folded.clone().unwrap_or_else(|| Rc::from(Vec::new()));
        let fold = |s: &str| (self.env.fold)(s);
        let q = ddi_library::search::Query::new(&text, &fold);
        let mut named = Vec::new();
        let mut placed = Vec::new();
        for (k, (names, wh)) in folded.iter().enumerate() {
            if q.matches(names) {
                named.push(k);
                continue;
            }
            if q.matches_in(&[names.as_str(), wh.as_str()]) {
                placed.push(k);
            }
        }
        named.extend(placed);
        self.home.found = named;
        self.home.found_focus = self
            .home
            .found_focus
            .min(self.home.found.len().saturating_sub(1));
    }

    /// Opens result `j`: its home section on its row; at Basic an
    /// Advanced one shown there for the visit.
    fn open_found(&mut self, j: usize, root: &mut Actor, cx: &mut Cx) {
        let Some(f) = self
            .home
            .found
            .get(j)
            .and_then(|&k| self.home.index.as_ref()?.get(k).cloned())
        else {
            return;
        };
        self.home.found_focus = j;
        if self.home.find.typing() {
            self.home.find.stop(root, cx);
        }
        let shown = self.data.sections.iter().position(|s| s.id == f.section).and_then(|i| {
            let r = self.data.sections[i]
                .options
                .iter()
                .position(|o| o.id == f.id && o.also.is_none())?;
            Some((i, r))
        });
        match shown {
            Some((i, r)) => self.enter_section(i, Some(r), root, cx),
            // Hidden at this level: shown for the visit.
            None => {
                if let Some(d) = self
                    .shell
                    .clone()
                    .and_then(|s| s(OptionsCall::Reveal { id: f.id.clone() }, cx))
                {
                    self.set_data(d, root, cx);
                }
            }
        }
    }

    /// Starts typing in the find field.
    fn begin_find(&mut self, root: &mut Actor, cx: &mut Cx) {
        cx.focus("Find");
        let activate = Input::Activate {
            name: "Find".into(),
        };
        let none = |_: &str| Vec::new();
        self.home.find.input(&activate, root, cx, &none);
    }

    /// Typing in the find field ended and the focus is still on it
    /// (Escape, a press on nothing, something opened over the home): the
    /// focus goes to what it found, else to the tile. Left on the field,
    /// its ring would show it as typed into still, while Backspace and
    /// Escape are Back.
    fn find_left(&mut self, cx: &mut Cx) {
        if cx.focused() != Some("Find") {
            return;
        }
        if self.home.query.trim().is_empty() {
            cx.focus(tile_name(self.home.tile));
        } else {
            cx.focus("FoundList");
        }
    }

    /// The find's text changed: what it finds, shown.
    fn found_changed(&mut self, text: String, root: &mut Actor, cx: &mut Cx) {
        if text == self.home.query {
            return;
        }
        self.home.query = text;
        self.home.found_focus = 0;
        self.home.found_scroll = 0.0;
        self.find_now(cx);
        self.home_refresh(root, cx);
    }

    /// The find cleared (its ×), and typed into: a press on the × ended
    /// the typing as any press outside the field does, and a field left
    /// focused without it would take the next Backspace as Back.
    fn clear_find(&mut self, root: &mut Actor, cx: &mut Cx) {
        self.home.find.text.clear();
        if self.home.find.typing() {
            cx.set_text("");
        }
        crate::widgets::set_text(root, &self.home.find.text_actor(), "");
        self.found_changed(String::new(), root, cx);
        if self.home.find.typing() {
            cx.focus("Find");
        } else {
            self.begin_find(root, cx);
        }
    }

    pub(super) fn home_focusables(&self) -> Vec<Focusable> {
        let n = self.tiles();
        let cols = self.home.places.cols.max(1);
        let finding = !self.home.query.trim().is_empty();
        // The focused tile first: what the home's first focus is.
        let mut v = Vec::new();
        let mut find = Focusable::new("Find");
        find.down = Some(if finding {
            "FoundList".into()
        } else {
            tile_name(self.home.tile.min(n.saturating_sub(1)))
        });
        v.push(find);
        if !self.home.query.is_empty() {
            let mut clear = Focusable::new("FindClear");
            clear.down = find_down(finding, self.home.tile);
            v.push(clear);
        }
        if finding {
            v.push(Focusable::new_list("FoundList"));
        } else {
            for i in 0..n {
                let (r, c) = (i / cols, i % cols);
                let mut t = Focusable::new(tile_name(i));
                t.left = (c > 0).then(|| tile_name(i - 1));
                t.right = (c + 1 < cols && i + 1 < n).then(|| tile_name(i + 1));
                t.up = Some(if r == 0 {
                    "Find".into()
                } else {
                    tile_name(i - cols)
                });
                t.down = if i + cols < n {
                    Some(tile_name(i + cols))
                } else if r + 1 < n.div_ceil(cols) {
                    Some(tile_name(n - 1))
                } else {
                    None
                };
                v.push(t);
            }
        }
        let first = v
            .iter()
            .position(|f| {
                f.name
                    == if finding {
                        "FoundList".to_string()
                    } else {
                        tile_name(self.home.tile)
                    }
            })
            .unwrap_or(0);
        let lead = v.remove(first);
        v.insert(0, lead);
        let mut more = Focusable::new("More");
        more.down = Some("Find".into());
        v.push(more);
        v.push(Focusable::new("Back"));
        if !self.places.compact {
            v.push(Focusable::new("Link.Back"));
            if self.can_calibrate() {
                v.push(Focusable::new("Link.Calibrate"));
            }
        }
        v
    }

    pub(super) fn home_active(&self, focused: Option<&str>) -> Option<String> {
        match focused {
            Some("FoundList") => Some(format!("Found{}", self.home.found_focus)),
            other => other.map(str::to_owned),
        }
    }

    pub(super) fn home_cursor(&self, target: &hit::Target) -> Option<crate::request::Cursor> {
        if let Some(c) = self.home.find.cursor(target) {
            return Some(c);
        }
        (tile_of(target).is_some() || found_of(target).is_some() || target.within("FindClear"))
            .then_some(crate::request::Cursor::Pointer)
    }

    pub(super) fn home_publish(&self) {
        let mut st = self.env.state.borrow_mut();
        st.screen = "options".into();
        st.options_view = "home".into();
        st.compact = self.places.compact;
        let section = self.data.sections.get(self.home.tile);
        st.section = section.map(|s| s.id.clone()).unwrap_or_default();
        st.option = section.map_or_else(
            || {
                if Some(self.home.tile) == self.level_tile() {
                    m::show_advanced().into()
                } else {
                    String::new()
                }
            },
            |s| s.name.clone(),
        );
        st.option_id = String::new();
        st.option_also = String::new();
        st.value = section.map(|s| s.glance.clone()).unwrap_or_default();
        st.option_rows = Vec::new();
        st.options_level = format!("{:?}", self.data.level);
        st.option_sections = self.data.sections.iter().map(|s| s.id.clone()).collect();
        st.notice = self.data.notice.clone();
        st.scroll = 0.0;
        st.find = self.home.query.clone();
        {
            let drawn = self.pics.asked.drawn.borrow();
            let asked = &self.pics.asked.stills;
            st.home_stills = [asked.len(), asked.iter().filter(|s| drawn.contains(&s.source)).count()];
            st.home_shown = asked.iter().filter(|s| self.pics.shown.contains(&s.source)).count();
        }
        st.found = match &self.home.index {
            Some(index) if !self.home.query.trim().is_empty() => self
                .home
                .found
                .iter()
                .filter_map(|&k| index.get(k))
                .map(|f| format!("{}/{}", f.section, f.id))
                .collect(),
            _ => Vec::new(),
        };
        st.found_focus = (!st.found.is_empty()).then_some(self.home.found_focus);
    }

    /// An input on the home.
    pub(super) fn home_input(&mut self, input: &Input, root: &mut Actor, cx: &mut Cx) -> Handled {
        // The field's own: typing, its text, its submit and cancel.
        if matches!(input, Input::Text { .. }) {
            let none = |_: &str| Vec::new();
            let (handled, event) = self.home.find.input(input, root, cx, &none);
            if let Input::Text { change, .. } = input
                && matches!(
                    change,
                    crate::screen::TextChange::Cancel | crate::screen::TextChange::Blurred
                )
                && !self.home.find.typing()
            {
                self.find_left(cx);
            }
            match event {
                Some(FieldEvent::Changed(t)) => self.found_changed(t, root, cx),
                Some(FieldEvent::Submitted(t)) => {
                    self.found_changed(t, root, cx);
                    if !self.home.found.is_empty() {
                        self.open_found(self.home.found_focus, root, cx);
                    }
                }
                None => {}
            }
            return handled;
        }
        // Typing could not start (a controller's press in a browser, which
        // starts it only from a key or a tap): the field keeps the focus.
        if let Input::NeedsGesture(crate::UiRequest::StartTextInput { .. }) = input {
            self.home.find.refused(root);
            return Handled::Yes;
        }
        // A controller's button while typing (keys are the field's): the
        // field is left with its text, and the button does what it does.
        if matches!(input, Input::Menu { .. }) && self.home.find.typing() {
            self.home.find.stop(root, cx);
        }
        let on_found = cx.focused() == Some("FoundList");
        match input {
            // Down from the field being typed into: its results.
            Input::Key(k)
                if self.home.find.typing()
                    && k.down
                    && k.key == "ArrowDown"
                    && !self.home.found.is_empty() =>
            {
                self.home.find.stop(root, cx);
                self.home.found_focus = 0;
                cx.focus("FoundList");
                self.home_refresh(root, cx);
                Handled::Yes
            }
            Input::Key(k)
                if k.down
                    && !k.repeat
                    && !k.composing
                    && !self.home.find.typing()
                    && !k.modifiers.any_but_shift()
                    && k.key == "/" =>
            {
                self.begin_find(root, cx);
                Handled::Yes
            }
            Input::Menu { action, repeat } => match action {
                MenuAction::Up if on_found && self.home.found_focus == 0 && !repeat => {
                    cx.focus("Find");
                    Handled::Yes
                }
                MenuAction::Up if on_found => {
                    self.home.found_focus = self.home.found_focus.saturating_sub(1);
                    self.home_refresh(root, cx);
                    Handled::Yes
                }
                MenuAction::Down if on_found => {
                    self.home.found_focus =
                        (self.home.found_focus + 1).min(self.home.found.len().saturating_sub(1));
                    self.home_refresh(root, cx);
                    Handled::Yes
                }
                MenuAction::Left | MenuAction::Right if on_found => Handled::Yes,
                MenuAction::Start if on_found => {
                    self.open_found(self.home.found_focus, root, cx);
                    Handled::Yes
                }
                MenuAction::More => {
                    self.open_more(cx);
                    Handled::Yes
                }
                MenuAction::Previous | MenuAction::Next | MenuAction::Select
                    if self.home.query.trim().is_empty() =>
                {
                    let n = self.tiles().max(1);
                    let next = if *action == MenuAction::Previous {
                        self.home.tile + n - 1
                    } else {
                        self.home.tile + 1
                    } % n;
                    self.home.tile = next;
                    cx.focus(tile_name(next));
                    self.home_refresh(root, cx);
                    Handled::Yes
                }
                MenuAction::Back => {
                    self.leave(cx);
                    Handled::Yes
                }
                _ => Handled::No,
            },
            Input::Focus { to: Some(to), .. } => {
                if let Some(i) = to.strip_prefix("Tile").and_then(|n| n.parse::<usize>().ok()) {
                    self.home.tile = i;
                    self.home_refresh(root, cx);
                } else if to == "FoundList" {
                    self.home_refresh(root, cx);
                }
                Handled::No
            }
            Input::Wheel {
                target: Some(t),
                delta,
                ..
            } if t.within("HomeArea") => {
                self.scroll_home(delta[1] / self.places.zoom, root, cx);
                Handled::Yes
            }
            Input::Pointer {
                target: Some(t),
                gesture: Gesture::Drag { delta },
                ..
            } if t.within("HomeArea") => {
                self.scroll_home(-delta[1] / self.places.zoom, root, cx);
                Handled::Yes
            }
            Input::Pointer {
                target: Some(t),
                gesture: Gesture::Tap,
                ..
            } if found_of(t).is_some() => {
                let j = found_of(t).unwrap_or(0);
                cx.focus("FoundList");
                self.open_found(j, root, cx);
                Handled::Yes
            }
            Input::Pointer {
                target: Some(t),
                gesture: Gesture::Tap,
                ..
            } if tile_of(t).is_some() => {
                let i = tile_of(t).unwrap_or(0);
                self.open_tile(i, root, cx);
                Handled::Yes
            }
            Input::Activate { name } => {
                if name == "Find" {
                    self.begin_find(root, cx);
                } else if name == "FindClear" {
                    self.clear_find(root, cx);
                } else if name == "FoundList" {
                    self.open_found(self.home.found_focus, root, cx);
                } else if let Some(i) = name.strip_prefix("Tile").and_then(|n| n.parse().ok()) {
                    self.open_tile(i, root, cx);
                } else if let Some(i) = name.strip_prefix("Section").and_then(|n| n.parse().ok()) {
                    self.enter_section(i, None, root, cx);
                } else if name == "More" {
                    self.open_more(cx);
                } else if name == "Link.Back" || name == "Back" {
                    self.leave(cx);
                } else if name == "Link.Calibrate" {
                    self.calibrate(cx);
                } else if name == LEVEL_ITEM {
                    self.flip_level(root, cx);
                }
                Handled::Yes
            }
            _ => Handled::No,
        }
    }

    /// Tile `i` pressed: its section, or the level's switch flipped.
    fn open_tile(&mut self, i: usize, root: &mut Actor, cx: &mut Cx) {
        self.home.tile = i;
        if Some(i) == self.level_tile() {
            cx.focus(tile_name(i));
            self.flip_level(root, cx);
            return;
        }
        self.enter_section(i, None, root, cx);
    }

    /// The tiles or the results moved by hand by `dy`.
    fn scroll_home(&mut self, dy: f32, root: &mut Actor, cx: &mut Cx) {
        let h = self.home.places.area[3];
        if self.home.query.trim().is_empty() {
            let max = (self.tiles_height() - h).max(0.0);
            self.home.scroll = (self.home.scroll + dy).clamp(0.0, max);
            if let Some(t) = hit::find_mut(root, "Tiles") {
                call(t, "y", &[-self.home.scroll]);
            }
        } else {
            let total = self.home.found.len() as f32 * (FOUND_ROW + FOUND_GAP) - FOUND_GAP;
            self.home.found_scroll = (self.home.found_scroll + dy).clamp(0.0, (total - h).max(0.0));
            if let Some(t) = hit::find_mut(root, "Found") {
                call(t, "y", &[-self.home.found_scroll]);
            }
        }
        let _ = cx;
    }
}

/// Where Down goes from the find's Clear.
fn find_down(finding: bool, tile: usize) -> Option<String> {
    Some(if finding {
        "FoundList".into()
    } else {
        tile_name(tile)
    })
}

/// The home's parts and the edges they come in from: the bars as every
/// screen's with them, the field and the tiles from the right as a
/// section's rows.
const HOME_PARTS: [(&str, super::super::Edge); 9] = {
    use super::super::Edge::{FooterBar, HeaderBar, Right};
    [
        ("Header", HeaderBar),
        ("Back", HeaderBar),
        ("Title", HeaderBar),
        ("Saved", HeaderBar),
        ("More", HeaderBar),
        ("Footer", FooterBar),
        ("Find", Right),
        ("FindClear", Right),
        ("HomeArea", Right),
    ]
};

/// The parts in the shared bars, kept as they are when the view changes.
const BARS: [&str; 6] = ["Header", "Back", "Title", "Saved", "More", "Footer"];

/// The find's index from the rows shown, where no shell makes one (the
/// sample): each row in its home, in the wording shown alone.
fn local_index(data: &OptionsData) -> Rc<[Findable]> {
    let mut v = Vec::new();
    for s in &data.sections {
        for o in &s.options {
            if o.also.is_some() || (o.label.is_empty() && o.heading.is_none()) {
                continue;
            }
            let label = o.name();
            v.push(Findable {
                id: o.id.clone(),
                section: s.id.clone(),
                section_name: s.name.clone(),
                group: o.group.clone(),
                other_label: label.clone(),
                label,
                other_names: String::new(),
                value: o.value().to_string(),
                level: o.level,
            });
        }
    }
    v.into()
}
