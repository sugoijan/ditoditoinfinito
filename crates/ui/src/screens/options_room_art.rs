//! Settings' pictures of an online room's own rules made of the room's
//! own screen parts (round PX-K, plan `ui-levels`, section 37):
//! what a person in the room sees under each value, never people drawn
//! as figures. The players panel ([`super::select::panel_rows`]: its
//! state icons, its houses, its pop-over), the room's song list as its
//! song select draws it (its tabs, its status line, its notice, its rows,
//! [`super::options_explained_art::song_row`], and the footer's key
//! hints), and the notice a room gone or closed to someone says
//! ([`super::room::EndedDialog`]'s parts, `super::dialog`), each in the
//! room's own words.
//!
//! | Row | Tiles |
//! |---|---|
//! | If the host leaves | Pass it on: the players panel after the host left, the golden house on the next person's row (outlined, its pop-over saying Host), the old host's row marked as gone; Close the room: the same panel dimmed under the notice everyone gets, "This room has closed." |
//! | Who can add songs | the room's My songs tab as someone who isn't a host sees it: Hosts, the room's status line, what the room's songs are, and Enter adding nothing; Everyone, "Add songs to the room here. You've added 0 of …", the upload's notice, Enter's "Add to the room" |
//! | When the list is full | Remove the oldest: the room's list, the oldest song leaving it and the new one in, uploading; Refuse new songs: My songs saying "The room's song list is full. A song must be removed first." |
//! | Twitch bans | the host's players panel and, beside it, the notice each person the room keeps out gets, "You can't join this room.": nobody kept out, the one banned on the host's channel, or the one banned and the one the host blocked |
//! | Stages (a dial; round BP) | "Stage 2 of N" over the room's Picks part-way through a match of that many stages (Open: "Stage 2", the stages to come fainter with no end) |
//!
//! Each is laid out at the screens' own sizes in a canvas of its own and
//! scaled into the picture ([`fitted`]), as [`super::options_switch_art`]'s
//! Joining during a match is. Names are the CPU roster's invented ones; titles and
//! artists invented too.

use ddi_actor::Actor;
use ddi_engine::MenuInput;
use ddi_l10n::UiText;
use ddi_l10n::msg::room as rm;

use super::Env;
use super::frame;
use super::options_explained_art::{SongRow, song_row};
use super::room::{HostMark, Marks, PlayerRow, StateIcon};
use crate::look::{self, Spec, call};
use crate::screen::Cx;

/// The players panel's column, as the room's wide layout has it.
pub(super) const PANEL_W: f32 = 176.0;
/// A panel row's height and its head's (`select_players`).
pub(super) const PANEL_ROW: f32 = 24.0;
const PANEL_HEAD: f32 = 30.0;

/// The room's song select's parts' heights (`select_room`): its tabs, its
/// status line, a notice's line and its last line's pad, its notice's
/// text size.
const TABS_H: f32 = 34.0;
const STATUS_H: f32 = 40.0;
const NOTICE_LINE: f32 = 17.0;
const NOTICE_PAD: f32 = 6.0;
const NOTICE_SIZE: f32 = 13.0;

/// Roster name `k` (invented names, data).
pub(super) fn name(k: usize) -> String {
    let catalog = crate::state::cpu_roster::catalog();
    let n = catalog.get(k % catalog.len().max(1)).map_or("Mika", |c| &*c.name);
    UiText::data(n).into()
}

/// A person's row in the players panel: `name`, the house `host` gives,
/// its state `icon`, `me` the player.
pub(super) fn person(name: String, me: bool, icon: StateIcon, host: Option<HostMark>) -> PlayerRow {
    PlayerRow {
        name,
        me,
        // Counted among the players in the panel's head, but one gone.
        plays: icon != StateIcon::Left,
        marks: Marks {
            host,
            ..Marks::default()
        },
        icon,
        ..PlayerRow::default()
    }
}

/// The players panel's head and `rows` at `[x, y]`, and how tall it is.
fn panel(env: &Env, c: &mut Vec<Actor>, rows: Vec<PlayerRow>, [x, y]: [f32; 2]) -> f32 {
    let h = PANEL_HEAD + rows.len() as f32 * PANEL_ROW + 8.0;
    let shown = super::select::PanelShown { rows, cap: 8 };
    super::select::panel_rows(env, c, &shown, [x, y, PANEL_W, h]);
    h
}

/// Row `k`'s middle in a panel at `y`.
pub(super) fn panel_row_y(y: f32, k: usize) -> f32 {
    y + PANEL_HEAD + k as f32 * PANEL_ROW + PANEL_ROW / 2.0
}

/// The mark `name` round row `k` of a panel at `[x, y]` (If the host
/// leaves and Joining during a match, `options_switch_art::mid_match`).
pub(super) fn row_mark(env: &Env, name: &str, [x, y]: [f32; 2], k: usize) -> Actor {
    let at = [x + PANEL_W / 2.0, panel_row_y(y, k)];
    look::outlined(name, [PANEL_W + 10.0, PANEL_ROW], env.color("Accent"), 6.0, 1.5, at)
}

/// The notice a room gone for someone says ([`super::room::EndedDialog`]:
/// its title, its body in lines, its OK), `w` wide with its top left at
/// `[x, y]`, without the screen dimmed round it; and how tall it is.
fn notice(env: &Env, c: &mut Vec<Actor>, (title, body): (&str, &str), w: f32, [x, y]: [f32; 2]) -> f32 {
    let lines = super::dialog::wrap_lines(body, w - 48.0, 14.0);
    let h = 160.0 + lines.len() as f32 * 18.0;
    // The dialog's shell centered on a screen that puts it at `[x, y]`.
    let screen = [2.0 * x + w, 2.0 * y + h];
    let (parts, at) = super::dialog::shell_titled(env, screen, [w, h], title, false);
    c.extend(parts.into_iter().skip(1));
    super::dialog::dialog_body(env, c, &lines, at, w, |_| "Muted");
    let ok = [(super::room::ENDED_OK, String::from(ddi_l10n::msg::common::ok()), "Button")];
    c.extend(super::dialog::button_rows(env, &ok, 1, [at[0], at[1], w, h], 180.0));
    h
}

/// `parts`, laid out in a canvas `[cw, ch]` from its top left, scaled to
/// fill most of a picture `[w, h]` around its middle (0.96 of it).
pub(super) fn fitted(name: &str, parts: Vec<Actor>, [cw, ch]: [f32; 2], [w, h]: [f32; 2]) -> Actor {
    let mut inner = frame("Canvas", parts);
    call(&mut inner, "xy", &[-cw / 2.0, -ch / 2.0]);
    let k = (w * 0.96 / cw).min(h * 0.96 / ch);
    let mut f = frame(name, vec![inner]);
    call(&mut f, "zoom", &[k]);
    f
}

/// If the host leaves (round PX-K): Pass it on, the players panel once
/// the host has gone: their row marked as gone (its state icon Left,
/// faded), the golden house on the row of the one who hosts now,
/// outlined, its pop-over saying Host; Close the room, the same room's
/// panel, dimmed under the notice its members get, "This room has
/// closed." and OK.
pub fn host_leaves(env: &Env, size: [f32; 2], close: bool) -> Actor {
    let (cw, ch) = (420.0, 260.0);
    let mut c = Vec::new();
    let at = [(cw - PANEL_W) / 2.0, 14.0];
    let you = || person(rm::you().into(), true, StateIcon::Idle, None);
    if close {
        let rows = vec![
            person(name(1), false, StateIcon::Idle, Some(HostMark::CoHost)),
            you(),
            person(name(2), false, StateIcon::Idle, None),
        ];
        panel(env, &mut c, rows, at);
        c.push(look::quad_at("Dim", [cw * 2.0, ch * 2.0], [0.0, 0.0, 0.0, 0.6], [cw / 2.0, ch / 2.0]));
        let w = 340.0;
        let words = (String::from(rm::link_closed()), String::from(rm::ended_body()));
        let lines = super::dialog::wrap_lines(&words.1, w - 48.0, 14.0).len() as f32;
        let h = 160.0 + lines * 18.0;
        notice(env, &mut c, (&words.0, &words.1), w, [(cw - w) / 2.0, (ch - h) / 2.0]);
    } else {
        let mut gone = person(name(0), false, StateIcon::Left, None);
        gone.state = rm::table_left().into();
        let mut host = person(name(1), false, StateIcon::Idle, Some(HostMark::Host));
        host.sub = rm::role_host().into();
        let rows = vec![gone, host.clone(), you(), person(name(2), false, StateIcon::Idle, None)];
        panel(env, &mut c, rows, at);
        // The one who left, faded as the room's gone rows are.
        if let Some(r) = c.iter_mut().rev().find(|a| a.name == "Players0") {
            r.base_alpha = 0.5;
        }
        c.push(row_mark(env, "Marked", at, 1));
        let top = panel_row_y(at[1], 3) + PANEL_ROW / 2.0 + 10.0;
        let x1 = at[0] + PANEL_W + 30.0;
        c.push(super::select::panel_popover(env, &host, x1, top + 19.0, (top, top + 80.0)));
    }
    fitted("HostLeaves", c, [cw, ch], size)
}

/// A room's song list as its song select draws it: its tabs (`mine`: My
/// songs shown), its status line, its notice, `rows` (the `chosen` one
/// the one the list rests on) as the wheel places them, and its footer's
/// `hints`; in a canvas `w` wide, and how tall it is.
fn list(
    env: &Env,
    c: &mut Vec<Actor>,
    (mine, status, notice): (bool, &str, &str),
    (rows, chosen): (&[(SongRow, [f32; 2])], usize),
    hints: &[(&[&str], &str)],
    w: f32,
    cx: &mut Cx,
) -> f32 {
    let look = &*env.look;
    let (sx, sw) = (20.0, w - 40.0);
    // The tabs, the terms' button at the row's right end.
    let ty = TABS_H / 2.0 + 6.0;
    let terms = ddi_l10n::msg::pages::terms();
    let bw = (look::mono_width(&terms, 13.0) + 24.0).max(64.0);
    c.push(env.component("Button", "Button", &Spec::new([bw, TABS_H - 8.0], terms.as_str()), "Terms", [sx + sw - bw / 2.0, ty]));
    let mut x = sx;
    for (k, (label, on)) in [(rm::tab_room_songs(), !mine), (rm::tab_my_songs(), mine)].into_iter().enumerate() {
        let tw = (look::mono_width(&label, 13.0) + 28.0).max(96.0);
        let mut tab = env.component("Tab", "Button", &Spec::new([tw, TABS_H - 4.0], label.as_str()), &format!("Tab{k}"), [x + tw / 2.0, ty]);
        crate::widgets::play(&mut tab, if on { "Selected" } else { "Available" });
        c.push(tab);
        x += tw + 4.0;
    }
    // The status line, then the notice under it.
    let mut y = ty + TABS_H / 2.0;
    let mut line = env.text("Status", status, 14.0, 600, "Secondary");
    look::ellipsized(&mut line, sw);
    c.push(super::left(line, sx, y + STATUS_H / 2.0));
    y += STATUS_H;
    let lines = super::dialog::wrap_lines_at_most(notice, sw, NOTICE_SIZE, 3);
    for (i, l) in lines.iter().enumerate() {
        let mut t = env.text(&format!("Notice{i}"), l, NOTICE_SIZE, 400, "Muted");
        look::ellipsized(&mut t, sw);
        c.push(super::left(t, sx, y + NOTICE_LINE * (i as f32 + 0.5)));
    }
    y += lines.len() as f32 * NOTICE_LINE + NOTICE_PAD + 10.0;
    // The rows as the wheel places them round the chosen one.
    let pitch = look::metric(look, "Select.Wheel.Row", 56.0);
    let big = look::metric(look, "Select.Wheel.Selected", 76.0);
    let short = pitch - look::metric(look, "Select.Wheel.Gap", 6.0);
    let places: Vec<(look::WheelPlace, f32, f32)> = (0..rows.len())
        .map(|k| {
            let d = k as f32 - chosen as f32;
            let place = look::wheel(look, "Wheel", d);
            let height = if k == chosen { big } else { short };
            (place, d * pitch + place.y - short / 2.0, height)
        })
        .collect();
    let top = places.iter().map(|p| p.1).fold(f32::INFINITY, f32::min);
    let bottom = places.iter().map(|p| p.1 + p.2).fold(f32::NEG_INFINITY, f32::max);
    for (n, ((row, [shift, fade]), (place, ry, height))) in rows.iter().zip(places).enumerate() {
        let rw = sw - place.x;
        let at = [sx + place.x + rw / 2.0 + shift, y + ry - top + height / 2.0];
        let mut r = frame(&format!("Song{n}"), song_row(env, n, at, [rw, height], row));
        r.base_alpha = place.alpha * fade;
        c.push(r);
    }
    y += bottom - top + 12.0;
    // The footer's key hints under the list.
    let footer_h = env.metric("Footer.Height", 40.0);
    let screen = [w, y + footer_h];
    let pad: Vec<(&[MenuInput], &str)> = hints
        .iter()
        .filter(|(keys, _)| keys == &["ENTER"])
        .map(|(_, label)| (&[MenuInput::Confirm][..], *label))
        .collect();
    // The footer keeps its hints' words for the debug state: the
    // screen's own, which a picture of another screen leaves as they were.
    let kept = env.state.borrow().hints.clone();
    c.push(super::footer(env, screen, hints, &pad, "", &[], cx));
    env.state.borrow_mut().hints = kept;
    screen[1]
}

/// My songs' rows: the player's own songs (invented), the second chosen.
fn my_songs() -> Vec<(SongRow<'static>, [f32; 2])> {
    #[rustfmt::skip]
    let songs: [(&str, &str, &'static str); 3] = [
        ("Glass Harbor", "Kasa", "Accent"),
        ("Lantern Drift", "Noon Lantern", "Gold"),
        ("Midnight Ferris", "Ribbon", "Secondary"),
    ];
    songs
        .into_iter()
        .enumerate()
        .map(|(k, (title, artist, hue))| {
            (
                SongRow {
                    title,
                    line: UiText::data(artist).into(),
                    icon: None,
                    chosen: k == 1,
                    dim: 1.0,
                    hue,
                },
                [0.0, 1.0],
            )
        })
        .collect()
}

/// Who can add songs (round PX-K): the room's My songs tab as someone who
/// isn't a host sees it. Hosts: the room's status line (who is choosing),
/// what the room's songs are, and nothing for Enter; Everyone: "Add songs
/// to the room here. You've added 0 of the 12 songs you can add.", the
/// upload's notice, and Enter's "Add to the room".
pub fn who_adds(env: &Env, size: [f32; 2], everyone: bool, half: u32, cx: &mut Cx) -> Actor {
    let w = 520.0;
    let mut c = Vec::new();
    let (status, notice): (String, String) = if everyone {
        (rm::status_my_songs_count(0, half).into(), rm::upload_notice().into())
    } else {
        (rm::status_picker_first(name(0)).into(), rm::songs_notice().into())
    };
    let (song, add, back) = (
        String::from(ddi_l10n::msg::select::hint_song()),
        String::from(rm::add_song_use()),
        String::from(rm::tab_room_songs()),
    );
    let mut hints: Vec<(&[&str], &str)> = vec![(&["↑", "↓"], &song)];
    if everyone {
        hints.push((&["ENTER"], &add));
    }
    hints.push((&["M"], &back));
    let h = list(env, &mut c, (true, &status, &notice), (&my_songs(), 1), &hints, w, cx);
    fitted("WhoAdds", c, [w, h], size)
}

/// When the list is full (round PX-K). Remove the oldest: the room's list
/// (Room songs) as a song is added to it full, the oldest leaving it to
/// the right, faded, and the new one in, chosen, "Added by you ·
/// Uploading"; Refuse new songs: My songs saying why Enter adds nothing,
/// "The room's song list is full. A song must be removed first."
pub fn when_full(env: &Env, size: [f32; 2], refuse: bool, cx: &mut Cx) -> Actor {
    let w = 520.0;
    let mut c = Vec::new();
    let song = String::from(ddi_l10n::msg::select::hint_song());
    let h = if refuse {
        let (status, notice) = (String::from(rm::status_my_songs_full()), String::from(rm::upload_notice()));
        let (add, back) = (String::from(rm::add_song_use()), String::from(rm::tab_room_songs()));
        let hints: [(&[&str], &str); 3] = [(&["↑", "↓"], &song), (&["ENTER"], &add), (&["M"], &back)];
        list(env, &mut c, (true, &status, &notice), (&my_songs(), 1), &hints, w, cx)
    } else {
        let (status, notice) = (String::from(rm::status_pick_first()), String::from(rm::songs_notice()));
        let mine = String::from(rm::tab_my_songs());
        let ready: String = rm::song_ready().into();
        let by = |k: usize| String::from(rm::song_added_by(name(k + 3)));
        let row = |title, artist, by: String, hue| SongRow {
            title,
            line: rm::song_line(UiText::data(artist), &ready, by).into(),
            icon: Some(StateIcon::Ready),
            chosen: false,
            dim: 1.0,
            hue,
        };
        // The song just added, uploading (invented, as the others).
        let (title, artist) = ("Glass Harbor", "Kasa");
        let new = SongRow {
            line: rm::song_line(UiText::data(artist), rm::song_uploading(), rm::song_added_by_you()).into(),
            icon: Some(StateIcon::Loading(0.4)),
            chosen: true,
            ..row(title, artist, String::new(), "Accent")
        };
        // Sorted by title, as the list is: the oldest second, on its way
        // out to the right; the new one in its place by title.
        let rows = vec![
            (row("Afterglow Relay", "Noon Lantern", by(0), "Gold"), [0.0, 1.0]),
            (row("Daybreak Circuit", "Ribbon", by(1), "Secondary"), [90.0, 0.3]),
            (new, [0.0, 1.0]),
            (row("Midnight Ferris", "Tamsin Vale", by(2), "Attack.Line"), [0.0, 1.0]),
        ];
        let hints: [(&[&str], &str); 2] = [(&["↑", "↓"], &song), (&["M"], &mine)];
        list(env, &mut c, (false, &status, &notice), (&rows, 2), &hints, w, cx)
    };
    fitted("WhenFull", c, [w, h], size)
}

/// Twitch bans (round PX-K): the host's players panel and, beside it, the
/// notice the room gives each person it keeps out, in its own words
/// ("You can't join this room." and why other rooms still can be): Off,
/// nobody kept out, everyone in the panel; Bans, the one banned on the
/// host's channel out of it; Bans and blocks, the one the host blocked
/// too. Over the notice, the names of those it is shown to.
pub fn bans(env: &Env, size: [f32; 2], kind: usize) -> Actor {
    let (cw, ch) = (540.0, 264.0);
    let mut c = Vec::new();
    let out = kind.min(2);
    let mut rows = vec![
        person(rm::you().into(), true, StateIcon::Idle, Some(HostMark::Host)),
        person(name(0), false, StateIcon::Idle, None),
    ];
    // The banned one and the blocked one, in the room only where the
    // value lets them.
    for k in out..2 {
        rows.push(person(name(1 + k), false, StateIcon::Idle, None));
    }
    let at = [16.0, 16.0];
    panel(env, &mut c, rows, at);
    if out == 0 {
        return fitted("Bans", c, [cw, ch], size);
    }
    let (x, w) = (at[0] + PANEL_W + 32.0, 300.0);
    // Each one kept out, a name on a plate over the notice they get.
    let mut nx = x;
    for k in 0..out {
        let who = name(1 + k);
        let tw = look::mono_width(&who, 13.0) + 24.0;
        let mut plate = look::quad("Plate", [tw, 26.0], env.color("Plate2"));
        call(&mut plate, "cornerradius", &[13.0]);
        let mut text = env.text("Name", &who, 13.0, 600, "Text");
        call(&mut text, "xy", &[0.0, 0.0]);
        let mut f = frame(&format!("Who{k}"), vec![plate, text]);
        call(&mut f, "xy", &[nx + tw / 2.0, at[1] + 13.0]);
        c.push(f);
        nx += tw + 8.0;
    }
    let words = (String::from(rm::link_not_admitted()), String::from(rm::not_admitted_body()));
    notice(env, &mut c, (&words.0, &words.1), w, [x, at[1] + 40.0]);
    fitted("Bans", c, [cw, ch], size)
}

/// The Picks panel's width in a Stages picture, and the picks it shows
/// before its "▼ N more" (round BP).
const PICKS_W: f32 = 250.0;
const PICKS_SHOWN: usize = 4;
/// An open match's stages still to come: so many rows under the stage
/// played now, each fainter, with no end.
const OPEN_FADES: [f32; 2] = [0.45, 0.18];

/// A room's Stages (round BP): a match of `stages` (0: Open) part-way
/// through, as the room shows it: over it the stage's Standings heading,
/// "Stage 2 of N" (Open: "Stage 2"), large enough to read on the card;
/// under it the Picks panel ([`super::room::panel`], as the Players
/// pop-up and a follower's list show it): "2 of N" picked, Stage 1 played
/// (its song, its chart and the player's place and points), Stage 2
/// played now (its title in the accent), the rest "No song yet", past
/// [`PICKS_SHOWN`] the panel's own "▼ N more". Open: the count without a
/// total, and after the stage played now the next ones fainter and
/// fainter with no end.
pub fn stages(env: &Env, size: [f32; 2], stages: usize) -> Actor {
    use super::room::{PanelRow, PickRow};
    use ddi_chart::Difficulty;
    let open = stages == 0;
    // The rows the match has, or an open one's so far and to come.
    let n = if open { 2 + OPEN_FADES.len() } else { stages };
    let picked = n.min(2);
    let chart = |d: Difficulty, meter: u8| UiText::data(format!("{} {meter}", d.name())).to_string();
    let rows: Vec<PanelRow> = std::iter::once(PanelRow::Heading(
        rm::picks_heading().into(),
        rm::picks_count(picked, if open { 0 } else { stages }).into(),
    ))
    .chain((0..n).map(|i| {
        let (title, sub) = match (i, picked) {
            // Played, the player second of four.
            (0, 2) => (
                Some("Glass Harbor"),
                format!("{} · {}", chart(Difficulty::Hard, 9), rm::mark_short(2, 4, UiText::data("6"))),
            ),
            (0, _) => (Some("Glass Harbor"), chart(Difficulty::Hard, 9)),
            (1, _) => (Some("Lantern Drift"), chart(Difficulty::Challenge, 11)),
            _ => (None, String::new()),
        };
        PanelRow::Pick(PickRow {
            stage: rm::stage(i + 1).into(),
            title: title.map(|t| UiText::data(t).into()),
            sub,
            now: i + 1 == picked,
        })
    }))
    .collect();
    let row_h = super::room::panel_row_height(&rows[1]);
    let head = super::room::panel_row_height(&rows[0]);
    // Room for the picks shown, and for the mark under them.
    let height = head + PICKS_SHOWN as f32 * row_h + 24.0;
    let title_h = 48.0;
    let (cw, ch) = (PICKS_W + 24.0, title_h + height + 12.0);
    let title: String = rm::table_title(picked, if open { 0 } else { stages }).into();
    let mut title = env.text("Stages.Title", &title, 30.0, 700, "Text");
    look::ellipsized(&mut title, PICKS_W);
    let (mut panel, _) = super::room::panel(env, &rows, 0, [12.0, title_h, PICKS_W, height]);
    if open {
        // The stages to come, fainter each.
        for (k, fade) in OPEN_FADES.iter().enumerate() {
            let prefix = format!("Panel{}.", 3 + k);
            for a in panel.children_mut().iter_mut().filter(|a| a.name.starts_with(&prefix)) {
                a.base_alpha = *fade;
            }
        }
    }
    let c = vec![super::left(title, 12.0, 24.0), panel];
    fitted("Stages", c, [cw, ch], size)
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::*;
    use crate::look::Plain;

    /// A picture written out: drawn by `draw` in English on a plain look.
    fn drawn(draw: impl Fn(&Env, &mut Cx) -> Actor) -> String {
        format!("{:?}", picture(draw))
    }

    /// A picture drawn by `draw` in English on a plain look.
    fn picture(draw: impl Fn(&Env, &mut Cx) -> Actor) -> Actor {
        assert!(ddi_l10n::set_language("en"));
        let env = Env::new(Rc::new(Plain), Rc::new(|s: &str| s.to_string()));
        let mut cx = Cx::new(
            false,
            ddi_actor::screen::Viewport::new([1280.0, 720.0], [1280.0, 720.0], 1.0),
            0.0,
            0.0,
            None,
            Rc::default(),
        );
        draw(&env, &mut cx)
    }

    /// What `a` covers once drawn: every box in it, decorations too
    /// (`[left, top, right, bottom]`).
    fn extent(a: &Actor) -> [f32; 4] {
        fn walk(root: &Actor, path: &mut Vec<usize>, out: &mut Option<[f32; 4]>) {
            if let Some(b) = crate::hit::bounds(root, &crate::hit::IDENTITY, path) {
                *out = Some(out.map_or(b, |o| [o[0].min(b[0]), o[1].min(b[1]), o[2].max(b[2]), o[3].max(b[3])]));
            }
            let n = crate::hit::actor_at(root, path).map_or(0, |a| a.children().len());
            for i in 0..n {
                path.push(i);
                walk(root, path, out);
                path.pop();
            }
        }
        let root = frame("Root", vec![a.clone()]);
        let mut out = None;
        walk(&root, &mut Vec::new(), &mut out);
        out.expect("something drawn")
    }

    /// Joining during a match fitted as the room's other pictures are
    /// (round DA: [`fitted`], 0.96 of its picture; it zoomed to 0.92 of
    /// its own before): as large as its neighbors one way or the other,
    /// and nothing of it (the newcomer's mark, the pop-over) outside the
    /// picture at the sizes a card and a chooser's tiles draw it at.
    #[test]
    fn joining_during_a_match_is_fitted_as_its_neighbors() {
        for size in [[251.0, 116.0], [200.0, 90.0], [360.0, 400.0], [340.0, 400.0], [120.0, 300.0], [600.0, 100.0]] {
            for on in [false, true] {
                let a = picture(|env, cx| super::super::options_switch_art::mid_match(env, size, on, cx));
                let [l, t, r, b] = extent(&a);
                let [w, h] = size;
                let inside = l >= -w / 2.0 && r <= w / 2.0 && t >= -h / 2.0 && b <= h / 2.0;
                assert!(inside, "{size:?} {on}: [{l} {t} {r} {b}] outside the picture");
                let fill = ((r - l) / w).max((b - t) / h);
                assert!(fill > 0.94, "{size:?} {on}: {fill} of the picture");
            }
        }
    }

    /// The players panel's pictures written out, Joining during a match's
    /// (`options_switch_art::mid_match`) and If the host leaves' at both
    /// values, pinned by their hash (made through this file's helpers).
    /// Round SM2: a frame's text names its clip's room, nothing drawn
    /// moved.
    #[test]
    fn the_panel_pictures_draw_what_they_drew() {
        use std::hash::{Hash, Hasher};
        const PIN: u64 = 15407146743291047152;
        let mut text = String::new();
        for on in [false, true] {
            text += &drawn(|env, cx| super::super::options_switch_art::mid_match(env, [340.0, 400.0], on, cx));
            text += &drawn(|env, _| host_leaves(env, [320.0, 200.0], on));
        }
        let mut h = std::collections::hash_map::DefaultHasher::new();
        crate::testing::rounded(&text).hash(&mut h);
        assert_eq!(h.finish(), PIN, "{} bytes", text.len());
    }

    /// How many players panel rows a picture written out has.
    fn rows(d: &str) -> usize {
        (0..9).filter(|k| d.contains(&format!("name: \"Players{k}\""))).count()
    }

    /// If the host leaves: Pass it on, the panel with the new host's row
    /// outlined, the golden house there and its pop-over saying Host,
    /// the old host's row Left; Close, the notice "This room has closed."
    /// over the dimmed panel. The two never alike.
    #[test]
    fn if_the_host_leaves_shows_the_panel_or_the_room_closed() {
        let size = [320.0, 200.0];
        let pass = drawn(|env, _| host_leaves(env, size, false));
        let close = drawn(|env, _| host_leaves(env, size, true));
        assert!(pass.contains("Marked") && pass.contains("Players.Popover"));
        assert!(pass.contains("Players1.Host") && !pass.contains("Players1.CoHost"));
        assert!(pass.contains(&String::from(rm::role_host())));
        assert!(!pass.contains(&String::from(rm::link_closed())));
        assert_eq!(rows(&pass), 4);
        assert!(close.contains(&String::from(rm::link_closed())));
        assert!(close.contains(&String::from(rm::ended_body())));
        assert!(close.contains("Dim") && !close.contains("Marked"));
        assert_eq!(rows(&close), 3);
    }

    /// Who can add songs: My songs as someone who isn't a host sees it;
    /// Everyone, its status line's count, the upload's notice and Enter's
    /// "Add to the room"; Hosts, the room's own line and notice and no
    /// way to add.
    #[test]
    fn who_can_add_songs_is_my_songs_with_enter_or_without() {
        let size = [360.0, 250.0];
        let hosts = drawn(|env, cx| who_adds(env, size, false, 50, cx));
        let everyone = drawn(|env, cx| who_adds(env, size, true, 50, cx));
        let add = String::from(rm::add_song_use());
        assert!(everyone.contains(&add) && !hosts.contains(&add));
        assert!(everyone.contains(&String::from(rm::status_my_songs_count(0, 50))));
        assert!(everyone.contains(&String::from(rm::upload_notice()).chars().take(30).collect::<String>()));
        assert!(hosts.contains(&String::from(rm::status_picker_first(name(0)))));
        assert!(hosts.contains(&String::from(rm::songs_notice()).chars().take(30).collect::<String>()));
        for d in [&hosts, &everyone] {
            assert!(d.contains(&String::from(rm::tab_my_songs())) && d.contains("Glass Harbor"));
        }
    }

    /// Who can add songs' Everyone counts the songs someone who isn't a
    /// host may add as its sentence does: half of When you host's list,
    /// at the default size and at 24.
    #[test]
    fn who_can_add_songs_counts_as_its_sentence_does() {
        use super::super::chooser::Picture;
        use super::super::options_choosers::Make;
        use super::super::options_model::{OptionsModel, World};
        use crate::state::settings::Settings;
        for (size, half) in [(None, 50), (Some(24), 12)] {
            let mut settings = Settings::default();
            if let Some(size) = size {
                let mut hosting = settings.host_defaults();
                hosting.list.size = size;
                settings.hosting = Some(hosting);
            }
            let model = OptionsModel::new(settings, World::default());
            let rows: Vec<_> = model.rows_by_id(&["host.who_adds"]).collect();
            let spec = super::super::options_explained::spec(&model, "host.who_adds", &rows, Make::All).expect("a chooser");
            let Picture::Drawn(draw) = &spec.tiles[1].picture else {
                panic!("a drawing");
            };
            let everyone = drawn(|env, cx| draw(env, [360.0, 250.0], cx));
            assert!(everyone.contains(&String::from(rm::status_my_songs_count(0, half))), "{size:?}");
            let said = super::super::options_room::explains(&model, "rule.who_adds").expect("its sentences");
            assert!(said[1].contains(&half.to_string()), "{said:?}");
        }
    }

    /// When the list is full: Remove the oldest, the room's list with the
    /// new song uploading and the oldest faded on its way out; Refuse new
    /// songs, My songs' line saying the list is full.
    #[test]
    fn when_the_list_is_full_shows_the_list_or_the_refusal() {
        let size = [360.0, 250.0];
        let remove = drawn(|env, cx| when_full(env, size, false, cx));
        let refuse = drawn(|env, cx| when_full(env, size, true, cx));
        let full = String::from(rm::status_my_songs_full());
        assert!(refuse.contains(&full) && !remove.contains(&full));
        assert!(remove.contains(&String::from(rm::song_uploading())));
        assert!(remove.contains(&String::from(rm::song_added_by_you())));
        assert!(remove.contains("Daybreak Circuit") && !refuse.contains("Daybreak Circuit"));
        // No arrow: the list says it.
        for d in [&remove, &refuse] {
            assert!(!d.contains("Arrow") && !d.contains(".H0"));
        }
    }

    /// Stages (round BP): the room's Picks part-way through a match of so
    /// many stages under the stage's heading ("Stage 2 of 4"), the count
    /// its heading's ("2 of 4"), a row a stage up to four and the panel's
    /// own mark for the rest; Open, "Stage 2", the count alone and the
    /// stages to come fainter with no end. Every value a picture of its
    /// own.
    #[test]
    fn stages_are_the_room_s_picks_part_way() {
        let size = [300.0, 330.0];
        let picks = |n| drawn(|env, _| stages(env, size, n));
        let rows = |d: &str| (1..=20).filter(|k| d.contains(&format!("name: \"Panel{k}.Stage\""))).count();
        let heading = String::from(rm::picks_heading());
        let one = picks(1);
        assert!(one.contains(&String::from(rm::table_title(1, 1))));
        assert!(picks(16).contains(&String::from(rm::table_title(2, 16))));
        assert!(one.contains(&heading) && one.contains(&String::from(rm::picks_count(1, 1))));
        assert_eq!(rows(&one), 1);
        assert!(!one.contains(&String::from(rm::stage_empty())));
        let four = picks(4);
        assert!(four.contains(&String::from(rm::picks_count(2, 4))));
        assert_eq!(rows(&four), 4);
        assert!(four.contains(&String::from(rm::stage(4))) && four.contains(&String::from(rm::stage_empty())));
        assert!(!four.contains("Panel.Down"));
        // Stage 1 played: the player's place and points.
        assert!(four.contains(&String::from(rm::mark_short(2, 4, UiText::data("6")))));
        for (n, below) in [(5, 1), (16, 12)] {
            let d = picks(n);
            assert!(d.contains(&String::from(rm::picks_count(2, n))), "{n}");
            assert_eq!(rows(&d), 4, "{n}");
            assert!(d.contains(&String::from(rm::panel_more_below(below))), "{n}");
        }
        // Open: no total, two stages to come, fainter each, no mark.
        let open = picture(|env, _| stages(env, size, 0));
        let text = format!("{open:?}");
        assert!(text.contains(&String::from(rm::picks_count(2, 0))));
        assert!(text.contains(&String::from(rm::table_title(2, 0))));
        assert_eq!(rows(&text), 4);
        assert!(!text.contains("Panel.Down"));
        let alpha = |name: &str| {
            crate::hit::find(&open, name).and_then(|p| crate::hit::actor_at(&open, &p).map(|a| a.base_alpha))
        };
        assert_eq!(alpha("Panel2.Stage"), Some(1.0));
        let (a3, a4) = (alpha("Panel3.Stage").unwrap(), alpha("Panel4.Stage").unwrap());
        assert!(a3 < 1.0 && a4 < a3, "{a3} {a4}");
        let all: std::collections::BTreeSet<String> = (0..=16).map(picks).collect();
        assert_eq!(all.len(), 17, "a picture a value");
    }

    /// Twitch bans: the notice "You can't join this room." where anyone
    /// is kept out, a name over it for each one kept out (none, one,
    /// two), the panel a row fewer for each.
    #[test]
    fn twitch_bans_keep_out_none_one_or_two() {
        let title = String::from(rm::link_not_admitted());
        for kind in 0..3 {
            let d = drawn(|env, _| bans(env, [340.0, 160.0], kind));
            assert_eq!(d.matches(&title).count(), kind.min(1), "{kind}");
            assert_eq!(d.matches("name: \"Who").count(), kind, "{kind}");
            assert_eq!(rows(&d), 4 - kind, "{kind}");
        }
    }
}
