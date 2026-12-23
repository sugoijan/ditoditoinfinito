//! A multiplayer stage's results (feedback round B,
//! plan `multiplayer-prototype-progress`): where a play's four
//! graphs are, tabs. Round RT (the maintainer, 2026-12-20: split the
//! standings in two, the stage's and the match's, maybe configurable;
//! the attack lines on a tab of their own) made them Stage, Standings,
//! Stats and Graphs, Settings → Battle, "Stage results" choosing Split
//! (the default) or Combined (the one table before it).
//!
//! - **Stage** (Split, shown first): the stage alone, a line a starter in
//!   its order once the room confirmed it (as seated before, filling in
//!   as reports come), each led by its place in it: the name (You on a
//!   quiet plate, a bot labeled, a CPU's stars, the chart a stepped
//!   player finished on), the points the stage awarded, and how they
//!   performed: the ruleset's score or percent (as the player's settings
//!   show it), the grade, life at the end or when they went out, the
//!   longest combo and their judgments as one thin stacked bar in the
//!   ruleset's colors, the exact counts on a second line where the rows
//!   have room and for the row the pointer is over (the local player's
//!   otherwise) where they have not. Its places and points come in as the
//!   reorder's do (`results_reorder.rs`). A one-stage match has this tab
//!   alone, the match's result on top.
//! - **Standings**: the match alone (Split), a line a starter in its order
//!   after the stage, each led by its place in it and its move (round
//!   SR): each earlier stage's points (small, by the stage's number), this
//!   stage's and the total; after the match's last stage its result on
//!   top: the winner or winners, then everyone's final place and total.
//!   Its lines open on the match before the stage and slide to it after
//!   (round SR). Combined: both in one table in the match's order, with
//!   the stage's own place a column and, with attacks, those launched,
//!   received and the shocks stepped on.
//! - **Stats** (where the stage had attacks, or Adaptive charts someone
//!   moved on): the battle's numbers, a line a player in the stage's
//!   order, each led by its place in it: attacks launched, attacks
//!   received, shocks stepped on, the chart started and finished on, when
//!   their life ran out; under it the local player's own battle in short
//!   ([`battle_lines`], under the standings before round RT). Only what a
//!   stage reports already: nothing new is asked of the room or its peers.
//! - **Graphs**: the four graphs, as a play's results have them (none for
//!   a stage the player watched).
//!
//! The view moves by itself from Stage to Standings for the rows' slide
//! once the room has confirmed the stage (and the grade has landed), on
//! the frame the slide begins and the announcer's line of it is asked
//! for (under reduced motion, a plain change of tab when it would have
//! begun); a press on a tab or a key that changes it, before or during,
//! stops that for this showing (and does what it says); any other press
//! shows the end at once, the Standings at rest. The reveal's and the
//! announcer's times are those before the round
//! (`results_stage_tests::the_reveal_and_the_announcer_keep_their_times`),
//! whichever tab shows (review 7, proposed): the reorder, the announcer's
//! lines of it and the room's results seen run by the same clock on
//! every tab, the tables showing where it is when looked at, Stats its
//! places once the room has confirmed the stage.
//!
//! Left and Right (a keyboard's), the shoulders, a tap or the focus walk
//! change the tab; the one chosen by a press is remembered for the
//! session (never saved), the last stage's results opening on the
//! standings whatever it was, a tab this stage has not on the first. A
//! phone shows fewer columns, dropped in this order as the width runs out
//! (its text never made smaller): on Stage the judgments, the combo, life,
//! the grade; on the Standings the earlier stages' points, the first
//! stage's first; on Stats when they went out, then the chart; Combined
//! the attacks' three, the judgments, the combo, life, the grade, the
//! stage's place ([`columns`]). The tabs' buttons narrow to fit, their words whole.
//!
//! The local player's own battle marks (round A1; plan `announcer-revamp`,
//! section 2.23: feats their device read at their play's end, every one
//! earned, in the marks' order, `ddi_library::announcer::BattleMark`) are
//! in their own row of the Stage tab (and Combined's one table), beside
//! or under their name, and in a line under the Stats tab's table;
//! nobody else's row has any. They are icons of the pages' icon sheet
//! ([`MARKS_LOOK`]) after the name, smaller and under it where they do not
//! fit there, each named on a small card beside the row while the
//! pointer is over it, and all of them while the focus walk is on them (a
//! tap puts it there, a second takes it off); the other look, chips, is a
//! small plate a mark with its name. In both, those that do not fit before
//! the counts (a tall row's) or in the name's room (else) are dropped from
//! the lowest and counted after the rest.
//!
//! The room is read, never changed: what a line shows is
//! [`crate::state::room::StageTable`]. The screen keeps the room's
//! messages coming while it shows (an online room's socket), and once the
//! standings showed the confirmed stage the room's song select does not
//! pop them up again.
//!
//! A child module of `results` (it reads the screen's own fields).

use std::cell::Cell;

use ddi_l10n::msg::room as m;
use ddi_library::announcer::BattleMark;
use ddi_room::{Finish, ParticipantId, Run, StageId};
use serde::Serialize;

use super::*;
use crate::gesture::Gesture;
use crate::screens::page::Icon;
use crate::screens::play::Tier;
use crate::screens::results_reorder::{
    self as reorder, Moment, Move, ReorderTiming, drawing_order, line_at, line_in,
};
use crate::screens::room::points_text;
use crate::state::history::list_grade;
use crate::state::room::{RoomClient, SharedRoom, StageRow, StageTable};

/// Whose names a standings' table shows and who looks at it: a member's
/// room ([`RoomClient`]) or the room's public view (the audience's page,
/// `crate::screens::audience`). The table is drawn the same for both.
pub(crate) trait TableWho {
    /// A participant's name as the lists show it (You, a bot labeled, a
    /// CPU's own) and a CPU's level.
    fn label(&self, id: ParticipantId) -> (String, Option<u8>);
    /// The viewer's own line (none: nobody's, the audience).
    fn me(&self) -> Option<ParticipantId>;
    /// The viewer's own name shows, with its "You" badge.
    fn badge(&self) -> bool;
}

impl TableWho for RoomClient {
    fn label(&self, id: ParticipantId) -> (String, Option<u8>) {
        crate::screens::room::participant_label(self, self.member_of(id))
    }

    fn me(&self) -> Option<ParticipantId> {
        Some(RoomClient::me(self))
    }

    fn badge(&self) -> bool {
        self.own_name().is_some()
    }
}
use crate::state::settings::Settings;

/// The tabs' row's height, and the room under it.
const TABS_H: f32 = 32.0;
const TABS_GAP: f32 = 12.0;
/// A line's height at most, at least, and from where it has a second
/// line (the judgments' counts).
const ROW_MAX: f32 = 46.0;
const ROW_MIN: f32 = 26.0;
const ROW_TWO: f32 = 42.0;
/// From this tall a line has room for the mark of a step under the name
/// (every line the table draws).
const ROW_MARK_UNDER: f32 = ROW_MIN;
/// A phone's line.
const ROW_COMPACT: f32 = 30.0;
/// The column headings' height, and the pointed line's counts' under the
/// table.
const HEAD_H: f32 = 22.0;
const DETAIL_H: f32 = 22.0;

/// The tabs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Tab {
    /// The stage alone, in its order (round RT; a split table's first).
    #[default]
    Stage,
    /// The match's standings (the combined table: with the stage).
    Standings,
    /// The battle's numbers, a row a player (round RT), where the stage
    /// had attacks or Adaptive charts.
    Stats,
    Graphs,
}

impl Tab {
    /// Every tab, in the order they show.
    const ALL: [Tab; 4] = [Tab::Stage, Tab::Standings, Tab::Stats, Tab::Graphs];

    /// Its button's name.
    fn button(self) -> &'static str {
        match self {
            Tab::Stage => "Tab.Stage",
            Tab::Standings => "Tab.Standings",
            Tab::Stats => "Tab.Stats",
            Tab::Graphs => "Tab.Graphs",
        }
    }

    fn label(self) -> UiText {
        match self {
            Tab::Stage => m::results_tab_stage(),
            Tab::Standings => m::results_tab_standings(),
            Tab::Stats => m::results_tab_stats(),
            Tab::Graphs => m::results_tab_graphs(),
        }
    }

    /// Its panel's name (`Panel.<name>`).
    fn panel(self) -> &'static str {
        match self {
            Tab::Stage => "Stage",
            Tab::Standings => "Standings",
            Tab::Stats => "Stats",
            Tab::Graphs => "Graphs",
        }
    }

    /// The tab whose button is named `name`.
    fn of_button(name: &str) -> Option<Tab> {
        Tab::ALL.into_iter().find(|t| t.button() == name)
    }
}

/// What a table of the stage's results shows (round RT).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Layout {
    /// The stage and the match in one table (the Standings as they were
    /// before round RT).
    Combined,
    /// The stage alone, in its order, still (a split table's Stage).
    Stage,
    /// The match alone, in its order after the stage, sliding to it (a
    /// split table's Standings).
    Match,
    /// The battle's numbers, a row a player, in the stage's order.
    Stats,
}

/// Whether the stage had what the Stats tab shows: attacks, or Adaptive
/// charts someone started or finished on a chart of their own on (with
/// neither, a table of nothing).
fn has_stats(table: &StageTable) -> bool {
    // The player's marks' line is under its table (round A1): a mark
    // needs attacks or Adaptive charts, but climbed back can end on the
    // stage's own chart, which no row then names.
    table.attacks
        || !table.marks.is_empty()
        || (table.rules.charts == ddi_room::Charts::Adaptive
            && table.rows.iter().any(|r| {
                r.detail
                    .as_ref()
                    .is_some_and(|d| d.start.is_some() || d.chart.is_some())
            }))
}

/// How the local player's marks look on a stage's results (round A1: two
/// looks built to be compared; the one not kept is then deleted).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MarksLook {
    /// A small plate a mark, its name on it.
    Chips,
    /// A glyph a mark (the pages' icon sheet, `Page.Icons`), its name on a
    /// card while the pointer is over it or the focus walk on them.
    Icons,
}

/// The look the marks are drawn in.
pub const MARKS_LOOK: MarksLook = MarksLook::Icons;

thread_local! {
    /// The look the pictures draw (none: [`MARKS_LOOK`]).
    static LOOK_PICTURED: Cell<Option<MarksLook>> = const { Cell::new(None) };
}

/// Draws the marks in `look` (none: [`MARKS_LOOK`]) from here on, on this
/// thread: the pictures of both looks, and the tests of each.
#[doc(hidden)]
pub fn picture_marks_as(look: Option<MarksLook>) {
    LOOK_PICTURED.set(look);
}

/// The look the marks are drawn in now.
fn marks_look() -> MarksLook {
    LOOK_PICTURED.get().unwrap_or(MARKS_LOOK)
}

/// A mark's name.
fn mark_name(mark: BattleMark) -> UiText {
    match mark {
        BattleMark::Knockout => m::mark_knockout(),
        BattleMark::ClimbedBack => m::mark_climbed_back(),
        BattleMark::EveryShockDodged => m::mark_every_shock_dodged(),
        BattleMark::NeverInTrouble => m::mark_never_in_trouble(),
    }
}

/// A mark's cell in the pages' icon sheet (`assets/ui/icons.svg`).
fn mark_cell(mark: BattleMark) -> usize {
    let at = BattleMark::ALL.iter().position(|m| *m == mark);
    Icon::MARKS + at.unwrap_or(0)
}

/// The marks' names, in their order.
fn mark_names(marks: &[BattleMark]) -> Vec<String> {
    marks.iter().map(|&mk| mark_name(mk).into()).collect()
}

/// The marks named in one line, joined as the language joins a list.
fn marks_summary(marks: &[BattleMark]) -> String {
    let list = marks
        .iter()
        .map(|&mk| mark_name(mk))
        .rev()
        .reduce(|rest, first| m::marks_list(first, rest));
    list.map(|list| m::summary_marks(list).into())
        .unwrap_or_default()
}

/// The line under the Stats tab's table naming the local player's marks
/// (round A1), in their order; none where they earned none.
fn marks_line(table: &StageTable) -> Option<String> {
    (!table.marks.is_empty()).then(|| marks_summary(&table.marks))
}

/// The local player's marks as the debug state has them.
fn marks_said(table: &StageTable) -> Vec<String> {
    table.marks.iter().map(|mk| mk.name().to_string()).collect()
}

/// The marks whose names are shown (the icons look).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Named {
    #[default]
    None,
    /// The `k`th mark's, the pointer over it.
    One(usize),
    /// Every one's, the focus walk on them.
    All,
}

/// How a table draws the local player's marks in their row (round A1).
pub(crate) struct MarksDraw {
    pub look: MarksLook,
    /// The pages' icon sheet's texture (the icons look; none: a plate a
    /// mark where the look has no sheet).
    pub icons: Option<u32>,
    pub named: Named,
}

/// A chip's words' size (on every screen), its padding each side, its
/// height on a tall line and on a short one (a phone's, one line of
/// numbers); the room between two chips or icons.
const CHIP_TEXT: f32 = 10.0;
const CHIP_PAD: f32 = 6.0;
const MARK_TALL: f32 = 15.0;
const MARK_SHORT: f32 = 12.0;
const CHIP_GAP: f32 = 4.0;

/// An icon's side after the name, the longest drawn; under a name that
/// leaves no room for them it is what the line has there, clear of the
/// name, no less than the least.
const MARK_ICON: f32 = 18.0;
const ICON_LEAST: f32 = 9.0;
/// A tall line's icons' side under the name.
const ICON_UNDER: f32 = 16.0;
/// The size of the count of the icons that do not fit.
const ICON_MORE: f32 = 11.0;

/// The names' card: a line's height, its words' size and its icon's side,
/// and the padding around them.
const NAMES_LINE: f32 = 20.0;
const NAMES_TEXT: f32 = 12.0;
const NAMES_ICON: f32 = 14.0;
const NAMES_PAD: f32 = 8.0;

/// Where the marks stand under the name, on a line `row_h` tall whose
/// numbers' middle is `mid` (`two`: a tall line's first): the name's
/// middle, theirs and their height. A name reaches from 6 above its
/// middle to 9 under it (Japanese; Latin less), and an icon's shape is a
/// little smaller than its side.
fn marks_under(look: MarksLook, two: bool, mid: f32, row_h: f32) -> (f32, f32, f32) {
    match (look, two) {
        (MarksLook::Chips, true) => (mid, mid + 18.0, MARK_TALL),
        (MarksLook::Chips, false) => (mid - 5.0, mid + 8.0, MARK_SHORT),
        (MarksLook::Icons, true) => (mid, mid + 19.0, ICON_UNDER),
        (MarksLook::Icons, false) => {
            let half = (row_h / 2.0 - 1.0).min(17.0);
            let side = (2.0 * half - 16.0).clamp(ICON_LEAST, MARK_ICON);
            (mid - half + 6.0, mid + half - 1.0 - side / 2.0, side)
        }
    }
}

/// How many of the things `widths` wide fit side by side in `room`, the
/// last dropped first, with the count of those dropped (its words and
/// their width, by `width`); none where not even that fits.
fn fitting(
    widths: &[f32],
    room: f32,
    width: impl Fn(&str) -> f32,
) -> Option<(usize, Option<(String, f32)>)> {
    (0..=widths.len()).rev().find_map(|n| {
        let more = (n < widths.len()).then(|| {
            let text = String::from(m::marks_more(widths.len() - n));
            let w = width(&text);
            (text, w)
        });
        let all = widths[..n]
            .iter()
            .copied()
            .chain(more.iter().map(|(_, w)| *w));
        (spaced(all, CHIP_GAP) <= room).then_some((n, more))
    })
}

/// A mark's icon named `name`, `side` long, its middle at `at` (a plain
/// plate where the look has no sheet).
fn mark_icon(
    env: &Env,
    sheet: Option<u32>,
    mark: BattleMark,
    name: &str,
    side: f32,
    at: [f32; 2],
) -> Actor {
    let mut a = match sheet {
        Some(texture) => {
            let mut s = ddi_actor::Sprite::new(texture, vec![], [side, side]);
            s.shape.hide_unloaded = true;
            s.custom = Some(Icon::cell_rect(mark_cell(mark)));
            let mut a = named(Kind::Sprite(s), name);
            call(&mut a, "diffuse", &env.color("Gold"));
            a
        }
        None => {
            let mut q = quad(name, [side - 3.0, side - 3.0], env.color("Gold"));
            call(&mut q, "cornerradius", &[3.0]);
            q
        }
    };
    call(&mut a, "xy", &at);
    a
}

/// The card naming the marks `draw` has named (the icons look), a line
/// each with its icon: from `x` under the line `[top, bottom]`, or over it
/// where only there is room between `within`'s top and bottom; no further
/// than its right end. Nothing on it takes the pointer.
fn names_card(
    env: &Env,
    draw: &MarksDraw,
    marks: &[BattleMark],
    x: f32,
    [top, bottom]: [f32; 2],
    [from, to, right_end]: [f32; 3],
) -> Option<Actor> {
    let shown: Vec<(usize, BattleMark)> = marks
        .iter()
        .copied()
        .enumerate()
        .filter(|&(k, _)| match draw.named {
            Named::None => false,
            Named::One(one) => one == k,
            Named::All => true,
        })
        .collect();
    if shown.is_empty() {
        return None;
    }
    let names: Vec<String> = shown.iter().map(|&(_, mk)| mark_name(mk).into()).collect();
    let widest = names
        .iter()
        .map(|t| look::mono_width(t, NAMES_TEXT))
        .fold(0.0, f32::max);
    let text_at = NAMES_PAD + NAMES_ICON + 6.0;
    let w = text_at + widest + NAMES_PAD;
    let h = shown.len() as f32 * NAMES_LINE + NAMES_PAD;
    let x = x.min(right_end - w);
    let y = if bottom + 2.0 + h > to && top - 2.0 - h >= from {
        top - 2.0 - h
    } else {
        bottom + 2.0
    };
    let at = [x + w / 2.0, y + h / 2.0];
    let mut plate = quad_at("Card", [w, h], env.color("Raised"), at);
    call(&mut plate, "cornerradius", &[6.0]);
    let edge = look::outlined("Edge", [w, h], env.color("Line2"), 6.0, 1.0, at);
    let mut out = vec![plate, edge];
    for (line, (&(k, mark), name)) in shown.iter().zip(&names).enumerate() {
        let ly = y + NAMES_PAD / 2.0 + (line as f32 + 0.5) * NAMES_LINE;
        let icon_at = [x + NAMES_PAD + NAMES_ICON / 2.0, ly];
        out.push(mark_icon(
            env, draw.icons, mark, "Icon", NAMES_ICON, icon_at,
        ));
        let text = env.text(&format!("Marks.Name{k}"), name, NAMES_TEXT, 600, "Text");
        out.push(left(text, x + text_at, ly));
    }
    let mut card = frame("Marks.Names", out);
    card.decoration = true;
    Some(card)
}

/// Where the local player's marks are drawn on their line.
struct MarksAt {
    /// Their left end and their middle.
    at: [f32; 2],
    /// Their height, and the room they have.
    side: f32,
    room: f32,
    /// The line's top and bottom.
    line: [f32; 2],
    /// The name they are under (its left end, its right end, its middle):
    /// with no room between the two for the focus walk's outline, it goes
    /// around both.
    name: Option<[f32; 3]>,
}

/// The marks `marks` (highest first) as `draw` has them, where `place`
/// says: their actors (in a frame `Marks`, each `Mark<k>`) and where they
/// end. As many as fit, the lowest dropped first and counted after the
/// rest (`Marks.More`); none where not even that fits. The icons take a
/// tap anywhere in the line's height.
fn marks_drawn(
    env: &Env,
    draw: &MarksDraw,
    marks: &[BattleMark],
    place: &MarksAt,
) -> Option<(Actor, f32)> {
    let MarksAt {
        at: [x, y],
        side,
        room,
        line: [top, bottom],
        name,
    } = *place;
    let mut out = Vec::new();
    let mut at = x;
    match draw.look {
        MarksLook::Chips => {
            let names = mark_names(marks);
            let width = |t: &str| look::mono_width(t, CHIP_TEXT) + 2.0 * CHIP_PAD;
            let widths: Vec<f32> = names.iter().map(|t| width(t)).collect();
            let (n, more) = fitting(&widths, room, width)?;
            let chip = |name: &str, text: &str, w: f32, plate: Rgba, color: &str, at: f32| {
                let mut p = quad_at("Plate", [w, side], plate, [at + w / 2.0, y]);
                call(&mut p, "cornerradius", &[4.0]);
                let t = env.text("Name", text, CHIP_TEXT, 700, color);
                frame(name, vec![p, left(t, at + CHIP_PAD, y)])
            };
            for (k, (name, &w)) in names[..n].iter().zip(&widths).enumerate() {
                out.push(chip(
                    &format!("Mark{k}"),
                    name,
                    w,
                    with_alpha(env.color("Gold"), 0.16),
                    "Gold",
                    at,
                ));
                at += w + CHIP_GAP;
            }
            if let Some((text, w)) = more {
                out.push(chip(
                    "Marks.More",
                    &text,
                    w,
                    with_alpha(env.color("Text"), 0.08),
                    "Muted",
                    at,
                ));
                at += w + CHIP_GAP;
            }
        }
        MarksLook::Icons => {
            let width = |t: &str| look::mono_width(t, ICON_MORE);
            let (n, more) = fitting(&vec![side; marks.len()], room, width)?;
            for (k, &mark) in marks[..n].iter().enumerate() {
                let name = format!("Mark{k}");
                let middle = [at + side / 2.0, y];
                out.push(mark_icon(env, draw.icons, mark, &name, side, middle));
                at += side + CHIP_GAP;
            }
            if let Some((text, w)) = more {
                let t = env.text("Marks.More", &text, ICON_MORE, 600, "Muted");
                out.push(left(t, at, y));
                at += w + CHIP_GAP;
            }
            // Under them: what a tap may hit (drawn, faintly:
            // `crate::hit`), and what the focus walk's outline goes around
            // (the theme's outline takes a frame's `Plate`, and stands
            // some 3 out from it, which the insets here make up for).
            let end = at - CHIP_GAP;
            let area = |name: &str, [x0, y0, x1, y1]: [f32; 4], color| {
                let middle = [(x0 + x1) / 2.0, (y0 + y1) / 2.0];
                quad_at(name, [x1 - x0, y1 - y0], color, middle)
            };
            let faint = with_alpha(env.color("Text"), 0.004);
            let reach = area("Reach", [x - 3.0, top, end + 3.0, bottom], faint);
            let foot = y + side / 2.0 - 2.5;
            let around = match name {
                Some([from, to, middle]) => [from.min(x), middle - 5.0, to.max(end), foot],
                None => [x, y - side / 2.0 + 2.5, end, foot],
            };
            let plate = area("Plate", around, [0.0; 4]);
            out.splice(0..0, [reach, plate]);
        }
    }
    Some((frame("Marks", out), at - CHIP_GAP))
}

/// The room `widths` take side by side, `gap` between two.
fn spaced(widths: impl Iterator<Item = f32>, gap: f32) -> f32 {
    let (sum, n) = widths.fold((0.0, 0_usize), |(sum, n), w| (sum + w, n + 1));
    sum + gap * n.saturating_sub(1) as f32
}

/// A line's exact counts' size ([`counts`]) and the room between two.
const COUNT_TEXT: f32 = 12.0;
const COUNT_GAP: f32 = 9.0;

/// The width of a line's exact counts ([`counts`], all of them).
fn counts_width(row: &StageRowView) -> f32 {
    let widths = row.tiers.iter();
    spaced(
        widths.map(|n| look::mono_width(&n.to_string(), COUNT_TEXT)),
        COUNT_GAP,
    )
}

/// The match has one stage: its Stage and Standings would say the same
/// (round RT: a split table's Stage alone, the match's result on top).
fn one_stage(table: &StageTable) -> bool {
    !table.open_ended && table.of <= 1
}

/// The tabs of a stage's results, `split` or not (Settings → Battle,
/// "Stage results").
fn tabs_of(table: Option<&StageTable>, watched: bool, split: bool) -> Vec<Tab> {
    let mut v = if !split {
        vec![Tab::Standings]
    } else if table.is_some_and(one_stage) {
        vec![Tab::Stage]
    } else {
        vec![Tab::Stage, Tab::Standings]
    };
    if table.is_some_and(has_stats) {
        v.push(Tab::Stats);
    }
    if !watched {
        v.push(Tab::Graphs);
    }
    v
}

/// The table a tab shows (none: the graphs).
fn layout_of(tab: Tab, split: bool) -> Option<Layout> {
    match tab {
        Tab::Stage => Some(Layout::Stage),
        Tab::Standings if split => Some(Layout::Match),
        Tab::Standings => Some(Layout::Combined),
        Tab::Stats => Some(Layout::Stats),
        Tab::Graphs => None,
    }
}

thread_local! {
    /// The tab last chosen: for the session, never saved.
    static CHOSEN: Cell<Tab> = const { Cell::new(Tab::Stage) };
}

/// Forgets the tab chosen (tests: each starts as a session does).
#[cfg(test)]
pub fn forget_tab() {
    CHOSEN.set(Tab::Stage);
}

/// The tab last chosen in the session (tests).
#[cfg(test)]
pub fn opening_tab() -> Tab {
    CHOSEN.get()
}

/// The tab chosen as a press on it would (tests).
#[cfg(test)]
pub fn choose_tab(tab: Tab) {
    CHOSEN.set(tab);
}

/// Whether the results' tables are split (Settings → Battle, "Stage
/// results").
fn split_setting() -> bool {
    Settings::cached().stage_results == crate::state::settings::StageResults::Split
}

/// The tab a stage's results open on (round RT): the match's last stage's
/// on its standings (its result there); else the one last chosen in the
/// session; the first there is where that one is not.
fn opening(table: Option<&StageTable>, watched: bool, split: bool) -> Tab {
    let tabs = tabs_of(table, watched, split);
    let last = table.is_some_and(|t| t.number >= t.of);
    let tab = if last { Tab::Standings } else { CHOSEN.get() };
    if tabs.contains(&tab) { tab } else { tabs[0] }
}

/// Whether the view moves by itself to the Standings from `tab`, the one
/// a stage's results open on (round RT): from a split table's Stage tab,
/// where the match has the Standings beside it. Played or watched alike
/// (review 7).
fn auto_from(table: Option<&StageTable>, tab: Tab, split: bool) -> Auto {
    if split && tab == Tab::Stage && !table.is_some_and(one_stage) {
        Auto::Pending(None)
    } else {
        Auto::Off
    }
}

/// The view's move by itself from the Stage tab to the Standings for the
/// rows' slide (round RT).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Auto {
    /// None to make (Combined, a one-stage match, another tab opened).
    Off,
    /// To come: once the reorder begins, at the slide's start from its
    /// beginning (the screen's age then; under reduced motion when it
    /// would have begun).
    Pending(Option<f32>),
    /// Made.
    Done,
    /// A press on a tab (or a key that changes it) stopped it.
    Stopped,
}

impl Auto {
    fn name(self) -> &'static str {
        match self {
            Auto::Off => "off",
            Auto::Pending(_) => "pending",
            Auto::Done => "done",
            Auto::Stopped => "stopped",
        }
    }
}

/// The results' stage: its room, the tab shown and what was drawn.
pub(super) struct StageMode {
    room: SharedRoom,
    stage: StageId,
    pub(super) tab: Tab,
    /// The room's version the standings were drawn for.
    seen: Option<u64>,
    /// The line the pointer is over.
    pointed: Option<ParticipantId>,
    /// The first line shown, where they do not all fit.
    first: usize,
    /// The UI's clock at the last update (the room is looked at ten times
    /// a second while nothing moves).
    time: f64,
    /// The local player watched the stage (`watch-v0`): no play of their
    /// own, so the stage's winner where their judgments would be and no
    /// Graphs tab (there are none of theirs to draw).
    pub(super) watched: bool,
    /// The game is quitting once the room has answered the player's
    /// leaving, or at this time on the UI's clock.
    quit_at: Option<f64>,
    /// The player left the stage's play by the browser's Back
    /// ([`ResultsScreen::after_back`]): the room's question is asked once
    /// these results are up (where leaving the room costs something), and
    /// its Leave leaves through this shell.
    back: Option<(crate::screens::room::RoomShell, bool)>,
    /// The due notice's button was pressed here: these results are on
    /// their way back to the room and tell nothing more.
    going: bool,
    /// The standings' reorder (round SR, `results_reorder.rs`): where it
    /// is.
    reorder: Reorder,
    /// A press skipped the grade's reveal or the reorder, or another
    /// screen covered the results: the standings show the end at once
    /// (once the room has confirmed the stage).
    skipped: bool,
    /// Whether the room had confirmed the stage when a press skipped (its
    /// places known then: the announcer's lines of them are skipped too;
    /// confirmed after it, they are said at once, plan
    /// `announcer-revamp`, section 2.14, item 24).
    skip_known: Option<bool>,
    /// The announcer was told the points came in, the rows began to
    /// slide ([`StandingCue`]).
    voiced: (bool, bool),
    timing: ReorderTiming,
    /// The stage and the match on tabs of their own (round RT; Settings →
    /// Battle, "Stage results", read as the results open).
    split: bool,
    /// The view's move to the Standings by itself.
    auto: Auto,
    /// The pages' icon sheet's texture, for the marks' icons (round A1),
    /// once the screen has built.
    icons: Option<u32>,
    /// The mark's icon the pointer is over, and whether the focus walk is
    /// on the icons (their names shown).
    mark_hover: Option<usize>,
    marks_focused: bool,
    /// The table last drawn has the icons (none where they do not fit, or
    /// on a tab without them): the focus walk stops at them only then.
    icons_drawn: Cell<bool>,
}

/// Where a stage's standings' reorder is (round SR).
#[derive(Clone, Debug, PartialEq)]
enum Reorder {
    /// The match as it stood before the stage: until the grade has landed
    /// and the room has confirmed the stage.
    Before,
    /// Sliding from the order `from`, since the screen's age `at`: the
    /// whole reorder (`full`), or the rows alone, moved again once at rest
    /// (the room's order changed after it: no second reveal).
    Moving {
        at: f32,
        from: Vec<ParticipantId>,
        full: bool,
    },
    /// At rest in the order `drawn`, the icons shown.
    After { drawn: Vec<ParticipantId> },
}

impl Reorder {
    fn name(&self) -> &'static str {
        match self {
            Reorder::Before => "before",
            Reorder::Moving { .. } => "moving",
            Reorder::After { .. } => "after",
        }
    }
}

/// A table's starters' ids in its rows' order (the match's after the
/// stage, once confirmed).
fn ids(table: &StageTable) -> Vec<ParticipantId> {
    table.rows.iter().map(|r| r.participant).collect()
}

/// The stage's standings as the debug state shows them
/// (`ThemeState::stage`), for tests.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct StageView {
    pub tab: Tab,
    /// The tabs there are, in order (round RT).
    pub tabs: Vec<Tab>,
    /// Each table tab's columns and its rows' ids from the top down
    /// (round RT): what each tab shows at rest.
    pub tables: Vec<TableView>,
    pub number: u16,
    pub of: u16,
    /// The room confirmed the stage: places and awards are final.
    pub confirmed: bool,
    /// The columns shown, left to right.
    pub columns: Vec<String>,
    pub rows: Vec<StageRowView>,
    /// The local player's battle summary's lines, where the stage had
    /// attacks.
    pub summary: Vec<String>,
    /// The match's winners and everyone's final place and total, on the
    /// last stage once the match is over.
    pub winners: Vec<String>,
    pub result: Vec<(String, u16, String)>,
    /// The local player watched the stage: its winner or winners as the
    /// results' left side names them (no play of their own).
    pub watched: bool,
    pub stage_winners: Vec<String>,
    /// The rows' ids in the match's order before the stage (round SR:
    /// what the standings open on and move from); `rows` are in its order
    /// after the stage once confirmed.
    pub order_before: Vec<u64>,
    /// Where the reorder is (the results' own: `before`, `moving` or
    /// `after`; `after` where nothing moves, the pop-up's and the
    /// audience's).
    pub reorder: String,
    /// The stage and the match on tabs of their own (round RT, Settings →
    /// Battle, "Stage results": Split).
    pub split: bool,
    /// The view's move by itself from Stage to Standings: `off`,
    /// `pending`, `done` or `stopped` (by a press).
    pub auto: String,
    /// Round A1: the local player's own battle marks of the stage, highest
    /// first (`knockout`, `climbed back`, `every shock dodged`, `never in
    /// trouble`), as their play's end read them; the line under the Stats
    /// tab's table naming them; and the look they are drawn in.
    pub marks: Vec<String>,
    pub marks_line: Option<String>,
    pub marks_look: Option<MarksLook>,
}

/// A table tab as the debug state says it (round RT).
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct TableView {
    pub tab: Tab,
    pub columns: Vec<String>,
    /// The rows' ids from the top down, at rest.
    pub order: Vec<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct StageRowView {
    pub id: u64,
    pub name: String,
    pub me: bool,
    /// The local player's own name shows, with its "You" badge
    /// (`room::name_and_badge`).
    pub badge: bool,
    /// A CPU's level, from 1.
    pub level: Option<u8>,
    /// The stage's own place, once confirmed.
    pub place: Option<u16>,
    pub award: Option<String>,
    /// The match's total and place after the stage, once confirmed.
    pub total: Option<String>,
    pub rank: Option<u16>,
    /// The match's total and place before the stage (round SR: where the
    /// standings open; no place before the match's first stage).
    pub total_before: String,
    pub rank_before: Option<u16>,
    /// The place in the match moved: `up`, `down` or none.
    pub moved: Option<String>,
    /// The row's icon once the stage is confirmed (round SR): `up`,
    /// `down` or `same`; none on the match's first stage. By place, so
    /// rows tied before and after have the same.
    pub icon: Option<String>,
    /// The places moved, where it moved.
    pub moved_by: Option<u16>,
    /// Their result has come (always, once confirmed).
    pub reported: bool,
    pub score: String,
    pub grade: String,
    pub life: String,
    pub combo: Option<u32>,
    pub tiers: Vec<u32>,
    /// Where the battle has attacks: those they launched, those sent
    /// against them and the shocks they stepped on.
    pub attacks: Option<(u32, u32, u32)>,
    /// The points each earlier stage of the match awarded them (none for
    /// a stage they did not place in).
    pub stages: Vec<Option<String>>,
    /// When their life ran out or that they left ("Out 1:02", "Failed
    /// 1:02", "Left"); none where they finished.
    pub out: Option<String>,
    /// Where they finished on another chart than the stage's (a match's
    /// "Charts: Adaptive"): that chart, as the table marks it ("↓ Medium",
    /// "↑ Challenge").
    pub stepped: Option<String>,
    /// Their battle marks (round A1): the local player's own row alone.
    pub marks: Vec<String>,
}

/// A column of the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Col {
    Award,
    Total,
    /// The stage's own place (round SR: the rows are in the match's
    /// order, the match's place at their start).
    Place,
    Score,
    Grade,
    Life,
    Combo,
    Judgments,
    /// With attacks: those launched, those received, the shocks stepped
    /// on.
    Sent,
    Taken,
    Shocks,
    /// On the Stats tab: the chart started and finished on (Adaptive
    /// charts), and when their life ran out or that they left.
    Chart,
    Out,
    /// On the Standings tab: the points an earlier stage of the match (its
    /// number, from 1) awarded.
    Earlier(u16),
}

impl Col {
    fn name(self) -> String {
        String::from(match self {
            Col::Award => "award",
            Col::Total => "total",
            Col::Place => "place",
            Col::Score => "score",
            Col::Grade => "grade",
            Col::Life => "life",
            Col::Combo => "combo",
            Col::Judgments => "judgments",
            Col::Sent => "sent",
            Col::Taken => "taken",
            Col::Shocks => "shocks",
            Col::Chart => "chart",
            Col::Out => "out",
            Col::Earlier(n) => return format!("stage{n}"),
        })
    }

    /// Its heading in a table of `layout` of stage `number` (round RT: on
    /// the Stage tab the award is the stage's points; on the Standings
    /// each stage's column is headed by its number, this one's too).
    fn heading_in(self, layout: Layout, number: u16) -> UiText {
        match (layout, self) {
            (Layout::Stage, Col::Award) => m::table_points(),
            (Layout::Match, Col::Award) => UiText::data(number.to_string()),
            (_, Col::Earlier(n)) => UiText::data(n.to_string()),
            _ => self.heading(),
        }
    }

    fn heading(self) -> UiText {
        match self {
            Col::Award => m::table_award(),
            Col::Total => m::table_total(),
            Col::Place => m::table_place(),
            Col::Score => m::table_score(),
            Col::Grade => m::table_grade(),
            Col::Life => m::table_life(),
            Col::Combo => m::table_combo(),
            Col::Judgments => m::table_judgments(),
            Col::Sent => m::table_sent(),
            Col::Taken => m::table_taken(),
            Col::Shocks => m::table_shocks(),
            Col::Chart => m::table_chart(),
            Col::Out => m::table_went_out(),
            Col::Earlier(_) => UiText::data(String::new()),
        }
    }

    /// Its width in a table of `layout`: the Stats tab's wider, its
    /// numbers the table's own; with the three attack columns beside
    /// them, life and the judgments' strip a little narrower, for the
    /// names' room.
    fn width_in(self, layout: Layout, attacks: bool) -> f32 {
        match (layout, self) {
            (Layout::Stats, Col::Sent | Col::Taken | Col::Shocks) => 64.0,
            (Layout::Match, Col::Total) => 58.0,
            (_, Col::Life) if attacks => 70.0,
            (_, Col::Judgments) if attacks => 72.0,
            _ => self.width(),
        }
    }

    /// Its room in a table of `layout`: its width, and a gap before the
    /// score (the drops and the drawing both go by it).
    fn span_in(self, layout: Layout, attacks: bool) -> f32 {
        self.width_in(layout, attacks) + if self == Col::Score { 12.0 } else { 0.0 }
    }

    fn width(self) -> f32 {
        match self {
            Col::Award => 54.0,
            Col::Total => 50.0,
            Col::Place => 52.0,
            Col::Score => 82.0,
            Col::Grade => 52.0,
            Col::Life => 80.0,
            Col::Combo => 52.0,
            Col::Judgments => 96.0,
            Col::Sent => 34.0,
            Col::Taken => 40.0,
            Col::Shocks => 46.0,
            Col::Chart => 160.0,
            Col::Out => 104.0,
            Col::Earlier(_) => 40.0,
        }
    }
}

/// The columns a table `w` wide shows after the place and the name: all
/// of them where there is room, else without (in this order) the
/// judgments, the combo, life, the place in the match and the grade.
/// With `attacks`, three small ones more at the end (attacks launched,
/// attacks received, shocks stepped on), which take the combo's place
/// (the widest table has not the room for both beside the names) and go
/// first where the table is narrow.
fn columns(w: f32, attacks: bool) -> Vec<Col> {
    let all = [
        Col::Award,
        Col::Total,
        Col::Place,
        Col::Score,
        Col::Grade,
        Col::Life,
        Col::Combo,
        Col::Judgments,
        Col::Sent,
        Col::Taken,
        Col::Shocks,
    ];
    let dropped = [
        (Col::Sent, 700.0),
        (Col::Taken, 700.0),
        (Col::Shocks, 700.0),
        (Col::Judgments, 700.0),
        (Col::Combo, 640.0),
        (Col::Life, 560.0),
        // The stage's own place before its grade (round SR: the lines
        // are in the match's order, the stage's place a column).
        (Col::Grade, 480.0),
        (Col::Place, 400.0),
    ];
    all.into_iter()
        .filter(|c| !dropped.iter().any(|(d, least)| d == c && w < *least))
        .filter(|c| match c {
            Col::Sent | Col::Taken | Col::Shocks => attacks,
            Col::Combo => !(attacks && w >= 700.0),
            _ => true,
        })
        .collect()
}

/// A line's room at least beside the columns of a round RT table: they
/// drop, in their order, until it has it.
const NAME_MIN: f32 = 150.0;

/// The columns a table of `layout` `w` wide shows after the line's lead
/// and the name (round RT; the combined table's are [`columns`]'s): those
/// that drop going first, in their order, as the width runs out. The
/// Stage tab: the stage's points, the score, grade, life, combo and the
/// judgments (these four drop, the judgments first, then the combo, life
/// and the grade). The Standings: each earlier stage's points (dropping
/// from the first stage on), this stage's and the total. The Stats tab:
/// attacks launched, received and the shocks stepped on (with attacks),
/// the chart started and finished on (where someone moved), when someone
/// went out; the last two drop, in that order.
fn columns_in(layout: Layout, w: f32, table: &StageTable, rows: &[StageRowView]) -> Vec<Col> {
    let (mut cols, drops) = match layout {
        Layout::Combined => return columns(w, table.attacks),
        Layout::Stage => (
            vec![
                Col::Award,
                Col::Score,
                Col::Grade,
                Col::Life,
                Col::Combo,
                Col::Judgments,
            ],
            vec![Col::Judgments, Col::Combo, Col::Life, Col::Grade],
        ),
        Layout::Match => {
            let earlier: Vec<Col> = (1..table.number).map(Col::Earlier).collect();
            let mut c = earlier.clone();
            c.extend([Col::Award, Col::Total]);
            (c, earlier)
        }
        Layout::Stats => {
            let mut c = Vec::new();
            if table.attacks {
                c.extend([Col::Sent, Col::Taken, Col::Shocks]);
            }
            if rows.iter().any(|r| r.stepped.is_some()) {
                c.push(Col::Chart);
            }
            if rows.iter().any(|r| r.out.is_some()) {
                c.push(Col::Out);
            }
            (c, vec![Col::Out, Col::Chart])
        }
    };
    let need = |cols: &[Col]| -> f32 {
        LEAD + NAME_MIN
            + cols
                .iter()
                .map(|c| c.span_in(layout, table.attacks))
                .sum::<f32>()
    };
    for d in drops {
        if need(&cols) <= w {
            break;
        }
        cols.retain(|c| *c != d);
    }
    cols
}

/// The rows' indexes of `table` (whose rows are in the match's order)
/// from the top down in the stage's order (round RT: the Stage and Stats
/// tabs'): by the stage's place, else (not confirmed yet) as seated.
fn stage_order(table: &StageTable) -> Vec<usize> {
    let mut by: Vec<usize> = (0..table.rows.len()).collect();
    by.sort_by_key(|&k| {
        let row = &table.rows[k];
        (row.placement.map_or(u16::MAX, |p| p.place), row.participant)
    });
    by
}

/// The rows' places from the top in the stage's order, a slot a row of
/// `table`: [`stage_order`]'s inverse.
fn stage_slots(table: &StageTable) -> Vec<usize> {
    let by = stage_order(table);
    let mut slot = vec![0; by.len()];
    for (s, k) in by.into_iter().enumerate() {
        slot[k] = s;
    }
    slot
}

/// Where this device's Twitch chat could not show during the stage, why,
/// in one quiet line (round TW7): under the first tab's table.
fn chat_lines(table: &StageTable) -> Vec<String> {
    use ddi_chat::live::Trouble;
    table
        .chat
        .map(|t| {
            match t {
                Trouble::Access => m::chat_trouble_access(),
                Trouble::Refused => m::chat_trouble_refused(),
                Trouble::ChannelGone => m::chat_trouble_gone(),
                Trouble::Unreachable => m::chat_trouble_unreachable(),
                Trouble::NotAllowed => m::chat_trouble_not_allowed(),
            }
            .into()
        })
        .into_iter()
        .collect()
}

/// The local player's battle summary of the stage, in lines (where it
/// had attacks and was played here): whom their attacks went to and how
/// many, who attacked them, the shocks they stepped on, and a final
/// attack's draw; then, where this device's Twitch chat could not show
/// during the stage, why, in one quiet line (round TW7).
pub(super) fn summary_lines(r: &dyn TableWho, table: &StageTable) -> Vec<String> {
    let mut lines = battle_lines(r, table);
    lines.extend(chat_lines(table));
    lines
}

fn battle_lines(r: &dyn TableWho, table: &StageTable) -> Vec<String> {
    let Some(s) = table.summary.as_ref().filter(|_| table.attacks) else {
        return Vec::new();
    };
    let list = |of: &[(ParticipantId, u32)]| -> String {
        let names: Vec<String> = of
            .iter()
            .map(|(id, n)| {
                let name = name_of(r, *id).0;
                if *n > 1 {
                    format!("{name} ×{n}")
                } else {
                    name
                }
            })
            .collect();
        UiText::data(names.join(", ")).into()
    };
    let mut lines: Vec<String> = vec![
        if s.sent.is_empty() {
            m::summary_sent_none().into()
        } else {
            m::summary_sent(list(&s.sent)).into()
        },
        if s.taken.is_empty() {
            m::summary_taken_none().into()
        } else {
            m::summary_taken(list(&s.taken)).into()
        },
        m::summary_shocks(s.shocks).into(),
    ];
    if s.drawn_by_final_attack {
        lines.push(m::results_drawn_final_attack().into());
    }
    lines
}

/// A summary line's height.
const SUMMARY_LINE: f32 = 18.0;

/// How [`summary_lines`] flow into a table `w` wide: one after another
/// on a line while they fit, a dot between.
fn summary_flow(lines: &[String], w: f32) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for l in lines {
        // A line wider than the table (the chat's, round TW7) wraps on
        // lines of its own.
        if look::mono_width(l, 12.0) > w - 28.0 {
            out.extend(crate::screens::dialog::wrap_lines(l, w - 28.0, 12.0));
            continue;
        }
        match out.last_mut() {
            Some(last) if look::mono_width(last, 12.0) + look::mono_width(l, 12.0) + 24.0 <= w => {
                last.push_str("  ·  ");
                last.push_str(l);
            }
            _ => out.push(l.clone()),
        }
    }
    out
}

/// A participant's name as the lists show it (You, a bot labeled, a
/// CPU's own) and a CPU's level.
fn name_of(r: &dyn TableWho, id: ParticipantId) -> (String, Option<u8>) {
    r.label(id)
}

/// A percent in hundredths as shown ("99.50%"), never below 0 % (round
/// AC: a report from before it may carry one).
fn percent_text(hundredths: i32) -> String {
    let p = ddi_engine::rules::ddi::shown_hundredths(i64::from(hundredths));
    format!("{}%", ddi_engine::rules::ddi::hundredths_text(p))
}

/// A line's main number: the ruleset's score, or its percent where it
/// counts none or the player's settings show a DDI score as its percent
/// (the run's score where no detail came).
fn score_of(row: &StageRow, percent: bool) -> String {
    let text = match &row.detail {
        Some(d) => match (d.score, d.percent) {
            (Some(_), Some(p)) if percent => percent_text(p),
            (Some(score), _) => score.to_string(),
            (None, Some(p)) => percent_text(p),
            (None, None) => String::new(),
        },
        None => match row.run {
            Some(Run::Live { score, .. } | Run::Failed { score, .. }) => score.to_string(),
            _ => String::new(),
        },
    };
    UiText::data(text).into()
}

/// A line's life column: life at the end, when it ran out, or that they
/// left.
fn life_of(row: &StageRow) -> String {
    if let Some(out) = out_of(row) {
        return out;
    }
    let life = row
        .detail
        .as_ref()
        .map(|d| f64::from(d.life_ppm) / 1e6)
        .or(match row.run {
            Some(Run::Live { life, .. }) => Some(life),
            _ => None,
        });
    match life {
        Some(life) => UiText::data(format!("{:.0}%", life * 100.0)).into(),
        None => String::new(),
    }
}

/// When a line's life ran out, or that they left; none where they
/// finished.
fn out_of(row: &StageRow) -> Option<String> {
    let left =
        row.placement.is_some_and(|p| p.finish == Finish::Forfeit) || row.run == Some(Run::Forfeit);
    // Failed and played on (revision 15): when, said as failed.
    let failed = row.placement.is_some_and(|p| p.finish == Finish::Failed)
        || matches!(row.run, Some(Run::Failed { .. }));
    let out = row
        .detail
        .as_ref()
        .and_then(|d| d.out_at_ms)
        .map(|ms| ms as f32 / 1_000.0)
        .or(match row.run {
            Some(Run::Out { at } | Run::Failed { at, .. }) => Some(at as f32),
            _ => None,
        });
    if let Some(at) = out.filter(|_| failed) {
        Some(m::table_failed(UiText::data(super::super::data::clock(at))).into())
    } else if let Some(at) = out {
        Some(m::table_out(UiText::data(super::super::data::clock(at))).into())
    } else if left {
        Some(m::table_left().into())
    } else {
        None
    }
}

/// A line's grade (round AC): a forfeit's QUIT and an out or failed
/// competitor's F, as the room ranked them, whatever their report's
/// grade says (a report from before it, the letter of the few notes
/// judged before an interruption); else the reported grade.
fn grade_of<'a>(row: &StageRow, reported: &'a str) -> &'a str {
    let finish = row.placement.map(|p| p.finish);
    if finish == Some(Finish::Forfeit) || row.run == Some(Run::Forfeit) {
        ddi_engine::player::QUIT_GRADE
    } else if matches!(finish, Some(Finish::Failed | Finish::Eliminated))
        || matches!(row.run, Some(Run::Out { .. } | Run::Failed { .. }))
    {
        ddi_engine::rules::ddi::FAILED
    } else {
        reported
    }
}

/// What a line shows, in words and numbers.
fn row_view(r: &dyn TableWho, table: &StageTable, row: &StageRow, percent: bool) -> StageRowView {
    let (name, level) = name_of(r, row.participant);
    let reported = table.confirmed || row.run.is_some() || row.detail.is_some();
    let moving = Move::of(row.rank_before, row.rank);
    let moved = moving
        .filter(|mv| *mv != Move::Same)
        .map(|mv| mv.name().to_string());
    let d = row.detail.as_ref();
    StageRowView {
        id: row.participant.0,
        name,
        me: Some(row.participant) == r.me(),
        badge: Some(row.participant) == r.me() && r.badge(),
        level,
        place: row.placement.map(|p| p.place),
        award: row
            .placement
            .map(|p| m::table_award_value(points_text(p.points)).into()),
        total: row.total.map(|t| points_text(t).into()),
        rank: row.rank,
        total_before: points_text(row.total_before).into(),
        rank_before: row.rank_before,
        moved,
        icon: moving.map(|mv| mv.name().to_string()),
        moved_by: moving.map(Move::by).filter(|&n| n > 0),
        reported,
        score: if reported {
            score_of(row, percent)
        } else {
            String::new()
        },
        grade: d
            .map(|d| UiText::data(list_grade(grade_of(row, &d.grade))).into())
            .unwrap_or_default(),
        life: if reported {
            life_of(row)
        } else {
            String::new()
        },
        combo: d.map(|d| d.max_combo),
        tiers: d.map(|d| d.tiers.clone()).unwrap_or_default(),
        attacks: d.filter(|_| table.attacks).and_then(|d| {
            Some((
                d.attacks?,
                d.received.unwrap_or(0),
                d.shocks.unwrap_or(0),
            ))
        }),
        stages: row
            .stage_points
            .iter()
            .map(|p| p.map(|p| points_text(p).into()))
            .collect(),
        out: if reported { out_of(row) } else { None },
        // Under Adaptive with a chart of their own (round OC): where they
        // started, and where they finished if elsewhere; else where they
        // finished where it is not the stage's.
        stepped: d.and_then(|d| match (d.start.as_deref(), d.chart.as_deref()) {
            (Some(s), Some(c)) if s != c => {
                Some(m::table_started_moved(UiText::data(s), UiText::data(c)).into())
            }
            (Some(s), _) => Some(s.to_string()),
            (None, Some(c)) => {
                let c = UiText::data(c);
                Some(if d.harder { m::table_stepped_up(c) } else { m::table_stepped(c) }.into())
            }
            (None, None) => None,
        }),
        marks: if Some(row.participant) == r.me() {
            marks_said(table)
        } else {
            Vec::new()
        },
    }
}

/// The stage's standings as the debug state has them (the combined
/// table's: the audience's, whose seat watched the stage and has no
/// graphs).
pub(crate) fn view_of(r: &dyn TableWho, table: &StageTable, tab: Tab, w: f32) -> StageView {
    let shown = Shown {
        tab,
        watched: true,
        split: false,
        auto: Auto::Off,
        reorder: "after",
    };
    view_in(r, table, w, shown)
}

/// What the results' screen says of a stage's table beyond the table
/// itself ([`view_in`]): the tab shown, whether the stage was watched,
/// the tables split (round RT), the view's move and the reorder's step.
struct Shown {
    tab: Tab,
    watched: bool,
    split: bool,
    auto: Auto,
    reorder: &'static str,
}

/// [`view_of`] as `shown`: each field computed once, the columns the
/// shown tab's table's (the combined table's for the graphs).
fn view_in(r: &dyn TableWho, table: &StageTable, w: f32, shown: Shown) -> StageView {
    let Shown {
        tab,
        watched,
        split,
        auto,
        reorder,
    } = shown;
    let percent = shows_percent(table);
    let name = |id| name_of(r, id).0;
    let result = table.result.as_deref().unwrap_or_default();
    let rows: Vec<StageRowView> = table
        .rows
        .iter()
        .map(|row| row_view(r, table, row, percent))
        .collect();
    let tabs = tabs_of(Some(table), watched, split);
    let tables: Vec<TableView> = tabs
        .iter()
        .filter_map(|&tab| {
            let layout = layout_of(tab, split)?;
            Some(TableView {
                tab,
                columns: columns_in(layout, w, table, &rows)
                    .into_iter()
                    .map(Col::name)
                    .collect(),
                order: order_in(layout, table)
                    .into_iter()
                    .map(|k| table.rows[k].participant.0)
                    .collect(),
            })
        })
        .collect();
    let columns = match tables.iter().find(|t| t.tab == tab) {
        Some(t) => t.columns.clone(),
        None => columns(w, table.attacks)
            .into_iter()
            .map(Col::name)
            .collect(),
    };
    StageView {
        tab,
        tabs,
        tables,
        split,
        auto: auto.name().into(),
        number: table.number,
        of: table.of,
        confirmed: table.confirmed,
        columns,
        rows,
        summary: summary_lines(r, table),
        winners: result
            .iter()
            .filter(|(_, rank, _)| *rank == 1)
            .map(|(id, _, _)| name(*id))
            .collect(),
        result: result
            .iter()
            .map(|(id, rank, total)| (name(*id), *rank, points_text(*total).into()))
            .collect(),
        watched,
        stage_winners: stage_winners(r, table),
        order_before: table
            .order_before()
            .into_iter()
            .map(|k| table.rows[k].participant.0)
            .collect(),
        reorder: reorder.into(),
        marks: marks_said(table),
        marks_line: marks_line(table),
        marks_look: (!table.marks.is_empty()).then(marks_look),
    }
}

/// The rows' indexes of `table` from the top down in a table of
/// `layout`, at rest.
fn order_in(layout: Layout, table: &StageTable) -> Vec<usize> {
    match layout {
        Layout::Combined | Layout::Match => (0..table.rows.len()).collect(),
        Layout::Stage | Layout::Stats => stage_order(table),
    }
}

/// The stage's winner or winners by name (first place, once the room
/// confirmed it), each with a CPU's level.
fn stage_winners_of(r: &dyn TableWho, table: &StageTable) -> Vec<(String, Option<u8>)> {
    table
        .rows
        .iter()
        .filter(|row| row.placement.as_ref().is_some_and(|p| p.place == 1))
        .map(|row| name_of(r, row.participant))
        .collect()
}

fn stage_winners(r: &dyn TableWho, table: &StageTable) -> Vec<String> {
    stage_winners_of(r, table)
        .into_iter()
        .map(|(name, _)| name)
        .collect()
}

/// Whether the player's settings show the match's ruleset's score as its
/// percent (DDI's; the others show what they count).
fn shows_percent(table: &StageTable) -> bool {
    table.rules.ruleset == "ddi" && Settings::cached().ddi_percent()
}

/// The tiers the match's ruleset lists, for the judgments' colors.
fn tiers_of(table: &StageTable) -> Vec<Tier> {
    let rules = ddi_engine::rules::presets::by_id(&table.rules.ruleset)
        .unwrap_or_else(ddi_engine::rules::presets::itg);
    crate::screens::play::tiers(&rules)
}

/// A line's judgments as one thin stacked bar `w` wide ending at `x`,
/// each tier its share in the ruleset's color.
fn strip(env: &Env, name: &str, tiers: &[Tier], counts: &[u32], [x, y]: [f32; 2], w: f32) -> Actor {
    let total: u32 = counts.iter().sum();
    let mut c = vec![quad_at(
        "",
        [w, 6.0],
        with_alpha(env.color("Text"), 0.08),
        [x - w / 2.0, y],
    )];
    let mut at = x - w;
    if total > 0 {
        for (tier, &n) in tiers.iter().zip(counts) {
            let part = w * n as f32 / total as f32;
            if part > 0.0 {
                c.push(quad_at(
                    "",
                    [part, 6.0],
                    env.color(tier.color),
                    [at + part / 2.0, y],
                ));
                at += part;
            }
        }
    }
    frame(name, c)
}

/// A line's exact counts, each in its tier's color, ending at `x`.
fn counts(
    env: &Env,
    name: &str,
    tiers: &[Tier],
    row: &StageRowView,
    [x, y]: [f32; 2],
    room: f32,
) -> Actor {
    let mut c = Vec::new();
    let mut at = x;
    for (tier, n) in tiers.iter().zip(&row.tiers).rev() {
        let text = n.to_string();
        let w = look::mono_width(&text, COUNT_TEXT);
        if x - at + w > room {
            break;
        }
        c.push(right(env.numbers("", &text, COUNT_TEXT, tier.color), at, y));
        at -= w + COUNT_GAP;
    }
    frame(name, c)
}

/// What the table drew: its height, the lines shown and those there are.
pub(crate) struct Drawn {
    pub height: f32,
    pub shown: usize,
    pub first: usize,
    /// Where the lines do not all fit: the mark's line under them (its
    /// middle's y, its height) and whether lines are hidden below (else
    /// above only).
    pub more: Option<(f32, f32, bool)>,
    /// The local player's marks are drawn, as icons.
    pub icons: bool,
}

/// The standings' table from `[x, y]`, `w` wide: the match's result where
/// there is one, the headings, then a line a starter, in the match's order
/// after the stage with each line's move (round SR). `height`: the room
/// it has (lines sized to it, those that do not fit counted and scrolled
/// from `first`); `None` on a phone, whose lines are all shown. As the
/// room's pop-up and the audience's page show it: at rest, nothing moving
/// ([`standings_at`]).
#[allow(clippy::too_many_arguments)]
pub(crate) fn standings(
    env: &Env,
    r: &dyn TableWho,
    table: &StageTable,
    rect: [f32; 3],
    height: Option<f32>,
    pointed: Option<ParticipantId>,
    first: usize,
    out: &mut Vec<Actor>,
) -> Drawn {
    let lines = summary_lines(r, table);
    standings_at(
        env,
        r,
        table,
        rect,
        height,
        pointed,
        first,
        None,
        &Moment::AFTER,
        (Layout::Combined, &lines),
        None,
        out,
    )
}

/// The marks' icons' name in the focus walk (round A1, the icons look).
const MARKS_FOCUS: &str = "Marks";

/// What sits at a line's start (round SR): its place in the match, then
/// its move's icon and the places moved; the name after.
const LEAD: f32 = 50.0;
/// The icon's middle and the places moved's start, from the line's start;
/// the icon's size.
const ICON_AT: f32 = 27.0;
const MOVED_AT: f32 = 33.0;
const ICON: f32 = 9.0;

/// A line's move in the match as an icon `size` wide around `[x, y]`
/// (round SR): a triangle up (`Standing.Up`, a green), a triangle down
/// (`Standing.Down`, a red), a flat dash (`Standing.Same`, neutral).
/// Shapes of the 2D pass, never glyphs, and different by shape as well as
/// by color: each triangle a square turned on its corner, stretched and
/// cut in half by its frame's clip.
pub(crate) fn move_icon(env: &Env, name: &str, mv: Move, [x, y]: [f32; 2], size: f32) -> Actor {
    let up = matches!(mv, Move::Up(_));
    let shape = match mv {
        Move::Same => {
            let mut dash = quad_at("", [size, (size * 0.26).max(2.0)], env.color("Standing.Same"), [0.0, 0.0]);
            call(&mut dash, "cornerradius", &[1.0]);
            dash
        }
        Move::Up(_) | Move::Down(_) => {
            let color = env.color(if up { "Standing.Up" } else { "Standing.Down" });
            let (base, height) = (size, size * 0.86);
            let mut square = crate::look::quad("", [1.0, 1.0], color);
            call(&mut square, "cornerradius", &[0.04]);
            call(&mut square, "rotationz", &[45.0]);
            let mut rhombus = frame("", vec![square]);
            let k = std::f32::consts::SQRT_2;
            call(&mut rhombus, "zoomx", &[base / k]);
            call(&mut rhombus, "zoomy", &[2.0 * height / k]);
            // Its half toward the point in the clip, the box's middle on
            // the frame's.
            call(&mut rhombus, "y", &[if up { height / 2.0 } else { -height / 2.0 }]);
            let mut cut = frame("Shape", vec![rhombus]);
            cut.clip = Some([-base / 2.0 - 1.0, -height / 2.0, base / 2.0 + 1.0, height / 2.0]);
            cut
        }
    };
    let mut f = frame(name, vec![shape]);
    call(&mut f, "xy", &[x, y]);
    f.decoration = true;
    f
}

/// A line's move after its place in the match, the line starting at
/// `[x, y]` (round SR): its icon ([`move_icon`], named `name`) and, where
/// it moved, the places it moved, small in the icon's color (`Moved`).
pub(crate) fn move_lead(env: &Env, name: &str, mv: Move, [x, y]: [f32; 2]) -> Vec<Actor> {
    let mut v = vec![move_icon(env, name, mv, [x + ICON_AT, y], ICON)];
    if mv.by() > 0 {
        let color = if matches!(mv, Move::Up(_)) {
            "Standing.Up"
        } else {
            "Standing.Down"
        };
        let by = env.numbers("Moved", &mv.by().to_string(), 10.0, color);
        v.push(left(by, x + MOVED_AT, y + 0.5));
    }
    v
}

/// [`standings`] at `moment` of their reorder (round SR,
/// `results_reorder.rs`), the lines sliding from the order `from` (none:
/// the match's before the stage) to the match's after it. A table not
/// confirmed shows the match as it stood before the stage, whatever the
/// moment. `layout` the table drawn (round RT: a Stats tab's lines stand
/// in the stage's order, still, each led by its place in it) and `lines`
/// the quiet lines under it; `marks` how the local player's marks are
/// drawn in their row (round A1: the Stage tab's and Combined's tables
/// draw them; none, nowhere).
#[allow(clippy::too_many_arguments)]
pub(crate) fn standings_at(
    env: &Env,
    r: &dyn TableWho,
    table: &StageTable,
    [x, y, w]: [f32; 3],
    height: Option<f32>,
    pointed: Option<ParticipantId>,
    first: usize,
    from: Option<&[ParticipantId]>,
    moment: &Moment,
    (layout, lines): (Layout, &[String]),
    marks: Option<&MarksDraw>,
    out: &mut Vec<Actor>,
) -> Drawn {
    let moment = if table.confirmed {
        *moment
    } else {
        Moment::BEFORE
    };
    let percent = shows_percent(table);
    let tiers = tiers_of(table);
    let rows: Vec<StageRowView> = table
        .rows
        .iter()
        .map(|row| row_view(r, table, row, percent))
        .collect();
    let cols = columns_in(layout, w, table, &rows);
    // The match's order (the combined table, sliding) or the stage's
    // (round RT: the Stats tab's, still).
    let in_match = matches!(layout, Layout::Combined | Layout::Match);
    let width = |col: Col| col.width_in(layout, table.attacks);
    // The player's battle summary under the lines: its room first.
    let summary = summary_flow(lines, w);
    let summary_h = if summary.is_empty() {
        0.0
    } else {
        summary.len() as f32 * SUMMARY_LINE + 6.0
    };
    let height = height.map(|h| (h - summary_h).max(ROW_MIN));
    let mut ry = y;
    // The match's result on top: the winners, then everyone's final
    // place and total, three across; its room kept from the first, the
    // result itself coming in with the lines' moves (round SR: after the
    // reorder, never before it says who won).
    let result_from = out.len();
    // (A one-stage match's on its Stage tab, its only table.)
    let with_result = in_match || (layout == Layout::Stage && one_stage(table));
    if let Some(result) = table.result.as_ref().filter(|_| with_result) {
        let head = look::tracked(
            env.text("Final.Heading", &m::final_heading(), 11.0, 700, "Faint"),
            120,
        );
        out.push(left(head, x, ry + 8.0));
        let winners: Vec<String> = result
            .iter()
            .filter(|(_, rank, _)| *rank == 1)
            .map(|(id, _, _)| name_of(r, *id).0)
            .collect();
        let line = m::results_winners(winners.len(), UiText::data(winners.join(", ")));
        let mut t = env.text("Final.Winners", &line, 17.0, 700, "Gold");
        look::ellipsized(&mut t, w);
        out.push(left(t, x, ry + 28.0));
        ry += 42.0;
        let across = if w >= 600.0 { 3 } else { 2 };
        let cell = w / across as f32;
        // A large field's: the first few (a line of them) and the
        // player's own place, rather than everyone (the lines below have
        // them all).
        let listed: Vec<usize> = if result.len() > crate::screens::room::ROOM_OF_NINE {
            let mut v: Vec<usize> = (0..across.min(result.len())).collect();
            if let Some(mine) = result.iter().position(|(id, ..)| Some(*id) == r.me())
                && !v.contains(&mine)
            {
                v.push(mine);
            }
            v
        } else {
            (0..result.len()).collect()
        };
        for (k, (id, rank, total)) in listed.iter().map(|&k| (k, &result[k])) {
            let at = listed.iter().position(|&l| l == k).unwrap_or(k);
            let cx = x + (at % across) as f32 * cell;
            let cy = ry + (at / across) as f32 * 19.0 + 10.0;
            let me = Some(*id) == r.me();
            let color = if me { "Text" } else { "Secondary" };
            out.push(left(
                env.numbers(&format!("Final{k}.Rank"), &rank.to_string(), 13.0, "Muted"),
                cx,
                cy,
            ));
            let mut n = env.text(
                &format!("Final{k}.Name"),
                &name_of(r, *id).0,
                13.0,
                600,
                color,
            );
            look::ellipsized(&mut n, cell - 24.0 - 56.0);
            out.push(left(n, cx + 24.0, cy));
            out.push(right(
                env.numbers(
                    &format!("Final{k}.Total"),
                    &points_text(*total),
                    13.0,
                    color,
                ),
                cx + cell - 16.0,
                cy,
            ));
        }
        ry += listed.len().div_ceil(across) as f32 * 19.0 + 10.0;
    }
    if moment.icons < 1.0 {
        for a in &mut out[result_from..] {
            call(a, "basealpha", &[moment.icons]);
        }
    }
    // Where each column ends, right to left.
    let mut ends = Vec::new();
    let mut end = x + w;
    for col in cols.iter().rev() {
        ends.push((*col, end));
        end -= col.span_in(layout, table.attacks);
    }
    let end_of = |col: Col| ends.iter().find(|(c, _)| *c == col).map(|(_, e)| *e);
    let name_x = x + LEAD;
    let name_room = (end - 8.0 - name_x).max(60.0);
    // The headings.
    let hy = ry + HEAD_H / 2.0;
    let mut head = env.text("Head.Player", &m::table_player(), 11.0, 700, "Faint");
    look::ellipsized(&mut head, name_room);
    out.push(left(head, name_x, hy));
    for (col, end) in &ends {
        let mut t = env.text(
            &format!("Head.{}", col.name()),
            &col.heading_in(layout, table.number),
            11.0,
            700,
            "Faint",
        );
        look::ellipsized(&mut t, width(*col) - 4.0);
        out.push(right(t, *end, hy));
    }
    ry += HEAD_H;
    // The lines: sized to the room; a second line (the counts) where
    // they are tall enough, else the pointed line's counts under them.
    let n = rows.len().max(1) as f32;
    let (row_h, detail, fit) = match height {
        None => (ROW_COMPACT, false, rows.len()),
        Some(h) => {
            let room = (h - (ry - y)).max(ROW_MIN);
            let tall = (room / n).min(ROW_MAX);
            if tall >= ROW_TWO || !cols.contains(&Col::Judgments) {
                let row_h = tall.max(ROW_MIN);
                (row_h, false, ((room / row_h).floor() as usize).max(1))
            } else if (room - DETAIL_H) / n >= ROW_MIN {
                let room = room - DETAIL_H;
                let row_h = (room / n).clamp(ROW_MIN, ROW_MAX);
                (row_h, true, ((room / row_h).floor() as usize).max(1))
            } else {
                // No room for the pointed line's counts: the lines first.
                let row_h = tall.max(ROW_MIN);
                (row_h, false, ((room / row_h).floor() as usize).max(1))
            }
        }
    };
    let two = row_h >= ROW_TWO && cols.contains(&Col::Judgments);
    let more = rows.len() > fit;
    let shown = if more {
        fit.saturating_sub(1).max(1)
    } else {
        rows.len()
    };
    let first = first.min(rows.len().saturating_sub(shown));
    let top = ry;
    // Each line's place in the order it slides from (round SR): the
    // match's before the stage, or the order given; a line it does not
    // name after those it does.
    let from_ids: Vec<ParticipantId> = match from {
        Some(f) => f.to_vec(),
        None => table
            .order_before()
            .into_iter()
            .map(|k| table.rows[k].participant)
            .collect(),
    };
    // Each line's place from the top at rest (the match's order after the
    // stage: the rows' own; the stage's: by its places).
    let to_slot: Vec<usize> = if in_match {
        (0..rows.len()).collect()
    } else {
        stage_slots(table)
    };
    let from_slot: Vec<usize> = if !in_match {
        to_slot.clone()
    } else {
        let key = |k: usize| {
            from_ids
                .iter()
                .position(|id| *id == table.rows[k].participant)
                .unwrap_or(from_ids.len() + k)
        };
        let mut by: Vec<usize> = (0..rows.len()).collect();
        by.sort_by_key(|&k| key(k));
        let mut slot = vec![0; rows.len()];
        for (s, k) in by.into_iter().enumerate() {
            slot[k] = s;
        }
        slot
    };
    // The local player's line stays in view however far it is scrolled
    // (a large field's: the window's last line), in the order before as
    // after; a line coming into the window slides in from its edge, and
    // one leaving slides out of it.
    let me_at = rows.iter().position(|row| row.me);
    let keeping = crate::screens::room::window_keeping;
    let window_to = keeping(rows.len(), first, shown, me_at.map(|k| to_slot[k]));
    let window_from = keeping(rows.len(), first, shown, me_at.map(|k| from_slot[k]));
    let lines: Vec<(usize, f32, f32)> = (0..rows.len())
        .map(|k| {
            (
                k,
                line_in(&window_from, from_slot[k]),
                line_in(&window_to, to_slot[k]),
            )
        })
        .collect();
    let at = |&(_, a, b): &(usize, f32, f32)| line_at(a, b, moment.slide);
    let seen: Vec<(usize, f32, f32)> = lines
        .into_iter()
        .filter(|l| at(l) > -1.0 && at(l) < shown as f32)
        .collect();
    let moving = seen.iter().any(|&(_, a, b)| a != b) && moment.slide > 0.0 && moment.slide < 1.0;
    let order = drawing_order(&seen.iter().map(|&(_, a, b)| (a, b)).collect::<Vec<_>>());
    let mut line_actors = Vec::new();
    // The local player's marks drawn as icons, and where their names go.
    let mut icons = false;
    let mut named_at = None;
    for (k, pos) in order.into_iter().map(|i| (seen[i].0, at(&seen[i]))) {
        let row = &rows[k];
        let ry = top + pos * row_h;
        let id = format!("Stand{k}");
        let mid = if two {
            ry + row_h / 2.0 - 8.0
        } else {
            ry + row_h / 2.0
        };
        let mut c = Vec::new();
        // The whole line takes the pointer (`crate::hit`: drawn, faintly).
        let plate_alpha = if row.me { 0.07 } else { 0.012 };
        let mut plate = quad_at(
            if row.me { "Me" } else { "" },
            [w + 16.0, row_h - 2.0],
            with_alpha(env.color("Text"), plate_alpha),
            [x + w / 2.0, ry + row_h / 2.0],
        );
        call(&mut plate, "cornerradius", &[6.0]);
        c.push(plate);
        let color = if row.me { "Text" } else { "Secondary" };
        // Its place in the match (round SR): before the stage until the
        // slide's middle, after it from there; its move's icon and the
        // places moved coming in with the slide's second half.
        let rank = if moment.after {
            row.rank.or(row.rank_before)
        } else {
            row.rank_before
        };
        if let Some(rank) = rank.filter(|_| in_match) {
            c.push(left(
                env.numbers("Rank", &rank.to_string(), 14.0, "Muted"),
                x,
                mid,
            ));
        }
        // A table in the stage's order (round RT): its place in the
        // stage there, coming in with the awards.
        if let Some(place) = row.place.filter(|_| !in_match && moment.awards > 0.0) {
            let mut p = env.numbers("Place", &place.to_string(), 14.0, "Muted");
            call(&mut p, "basealpha", &[moment.awards]);
            c.push(left(p, x, mid));
        }
        let mv = Move::of(row.rank_before, row.rank).filter(|_| in_match);
        if let Some(mv) = mv.filter(|_| moment.icons > 0.0) {
            for mut a in move_lead(env, "Move", mv, [x, mid]) {
                call(&mut a, "basealpha", &[moment.icons]);
                c.push(a);
            }
        }
        let stars_h = 11.0;
        let stars_w = crate::stars::width(stars_h);
        let after = if row.level.is_some() {
            stars_w + 8.0
        } else {
            0.0
        };
        // The chart they finished on, where they stepped: on its own line
        // under the name where the line has room for one (the counts'
        // line of a tall line), else after the name (and the stars). The
        // name keeps its room either way: the mark gives way, down to its
        // arrow.
        // (The Stats tab has the chart a column of its own.)
        let stepped = row
            .stepped
            .as_ref()
            .filter(|_| matches!(layout, Layout::Combined | Layout::Stage));
        // The local player's own marks (round A1), on that line too, after
        // the chart's mark.
        let marks_here = marks
            .filter(|_| row.me && !table.marks.is_empty())
            .filter(|_| matches!(layout, Layout::Combined | Layout::Stage));
        let (mut mark_y, mark_size) = if two { (mid + 18.0, 11.0) } else { (mid + 8.0, 10.0) };
        let mark_w = stepped.map_or(0.0, |t| look::mono_width(t, mark_size) + 8.0);
        let line = [ry + 1.0, ry + row_h - 1.0];
        let marks_here = marks_here.filter(|_| row_h >= ROW_MARK_UNDER);
        // The name's end where it is drawn whole, its badge and stars with it.
        let name_end = {
            let badge = if row.badge {
                crate::screens::room::badge_width(14.0)
            } else {
                0.0
            };
            look::mono_width(&row.name, 14.0) + badge + after
        };
        // The icons after the name, as others' stars are, where every one
        // fits there: at their full size, the line as it is without them.
        let beside = marks_here
            .filter(|draw| draw.look == MarksLook::Icons)
            .and_then(|draw| {
                let from = if two {
                    name_end
                } else {
                    name_end.max(mark_w - 8.0)
                } + 10.0;
                let n = table.marks.len();
                let room = name_room - from;
                (spaced((0..n).map(|_| MARK_ICON), CHIP_GAP) <= room).then_some(())?;
                let place = MarksAt {
                    // On the letters' middle, as the badge is.
                    at: [
                        name_x + from,
                        mid + crate::screens::room::badge_offsets(14.0).0,
                    ],
                    side: MARK_ICON,
                    room,
                    line,
                    name: None,
                };
                marks_drawn(env, draw, &table.marks, &place).map(|(a, _)| (a, place.at[0]))
            });
        // Else under it, from after the chart's mark, as far as the counts
        // of a tall line (all of them) or else the name's room. The line
        // makes room for them only where they are drawn.
        let mut marks_end = None;
        let mut marks_actor = None;
        let mut icons_from = None;
        let mut name_above = mid - 5.0;
        if let Some((a, from)) = beside {
            marks_actor = Some(a);
            icons_from = Some(from);
        } else if let Some(draw) = marks_here {
            let from = name_x + mark_w;
            let to = match end_of(Col::Judgments).filter(|_| two) {
                Some(end) => end - counts_width(row) - 12.0,
                None => name_x + name_room,
            };
            let (above, at, side) = marks_under(draw.look, two, mid, row_h);
            let place = MarksAt {
                at: [from, at],
                side,
                room: to - from,
                line,
                name: Some([name_x, name_x + name_end.min(name_room), above]),
            };
            if let Some((a, end)) = marks_drawn(env, draw, &table.marks, &place) {
                marks_actor = Some(a);
                marks_end = Some(end);
                (name_above, mark_y) = (above, at);
                icons_from = (draw.look == MarksLook::Icons).then_some(from);
            }
        }
        if let (Some(from), Some(draw)) = (icons_from, marks_here) {
            icons = true;
            // Over every line, once they are all drawn.
            named_at = Some((draw, from - NAMES_PAD, [ry, ry + row_h]));
        }
        let under = (stepped.is_some() || marks_end.is_some()) && row_h >= ROW_MARK_UNDER;
        let name_y = if under && !two { name_above } else { mid };
        let arrow_w = if stepped.is_some() && !under {
            look::mono_width("↑", 11.0) + 10.0
        } else {
            0.0
        };
        // Where the name and the stars do not fit side by side, the stars
        // go on the line under it, after the mark.
        let full = look::mono_width(&row.name, 14.0);
        let stars_below = under && row.level.is_some() && full + after > name_room;
        let name_w = if stars_below {
            full.min(name_room)
        } else {
            full.min((name_room - after - arrow_w).max(40.0))
        };
        // The local player's own name with its badge where both fit
        // (the badge goes first where they do not).
        let room_for = if row.badge {
            (name_room - arrow_w).max(40.0)
        } else {
            name_w
        };
        let (parts, name_w) = crate::screens::room::name_and_badge(
            env,
            "Name",
            &row.name,
            row.badge,
            (14.0, 600, color),
            [name_x, name_y],
            room_for,
        );
        c.extend(parts);
        if let Some(level) = row.level {
            let at = if stars_below {
                Some([name_x + mark_w, mark_y + 1.0])
            } else {
                (name_room >= name_w + after).then_some([name_x + name_w + 8.0, name_y + 1.0])
            };
            if let Some([sx, sy]) = at.filter(|[sx, _]| sx + stars_w <= name_x + name_room + 0.5) {
                c.push(crate::stars::stars_left(env, "Stars", level, stars_h, sx, sy));
            }
        }
        if let Some(stepped) = stepped {
            let (at, y) = if under {
                (name_x, mark_y)
            } else {
                (name_x + name_w + after + 8.0, mid)
            };
            let room = (name_x + name_room - at).min(mark_w);
            if room >= look::mono_width("↑", 11.0) {
                let mut t = env.text("Stepped", stepped, mark_size, 600, "Gold");
                look::ellipsized(&mut t, room);
                c.push(left(t, at, y));
            }
        }
        // (Over the name: a tap on it is one on the icons under it.)
        c.extend(marks_actor);
        // The counts' line keeps clear of a mark under the name.
        let counts_from = if let Some(end) = marks_end {
            end + 8.0
        } else if stars_below {
            name_x + mark_w + stars_w + 12.0
        } else if under {
            name_x + mark_w + 4.0
        } else {
            name_x
        };
        let number = |c: &mut Vec<Actor>, name: &str, text: &str, col: Col, color: &str| {
            if let Some(end) = end_of(col)
                && !text.is_empty()
            {
                // Never past its column (a longer language's "+12").
                let mut a = env.numbers(name, text, 14.0, color);
                look::ellipsized(&mut a, width(col));
                c.push(right(a, end, mid));
            }
        };
        // The stage's award and place coming in (round SR), the total
        // counting from the match's before the stage to after it.
        let from = c.len();
        if let Some(award) = row.award.as_ref().filter(|_| moment.awards > 0.0) {
            number(&mut c, "Award", award, Col::Award, "Accent");
        }
        if let (Some(place), Some(end)) = (row.place.filter(|_| moment.awards > 0.0), end_of(Col::Place)) {
            c.push(right(
                env.numbers("Place", &place.to_string(), 14.0, "Muted"),
                end,
                mid,
            ));
        }
        for a in &mut c[from..] {
            call(a, "basealpha", &[moment.awards]);
        }
        let total: String = match table.rows[k].total {
            Some(after) if moment.totals >= 1.0 => points_text(after).into(),
            Some(after) => m::points_value(reorder::counted(
                table.rows[k].total_before.as_f64(),
                after.as_f64(),
                moment.totals,
            ))
            .into(),
            None => row.total_before.clone(),
        };
        number(&mut c, "Total", &total, Col::Total, color);
        // The earlier stages' points (round RT, the Standings tab's).
        for (k, points) in row.stages.iter().enumerate() {
            if let Some(points) = points {
                let n = u16::try_from(k + 1).unwrap_or(u16::MAX);
                number(
                    &mut c,
                    &format!("Earlier{}", k + 1),
                    points,
                    Col::Earlier(n),
                    "Muted",
                );
            }
        }
        if let (Some(end), Some(text)) = (end_of(Col::Chart), row.stepped.as_ref()) {
            let mut t = env.text("Chart", text, 13.0, 600, "Gold");
            look::ellipsized(&mut t, width(Col::Chart) - 8.0);
            c.push(right(t, end, mid));
        }
        if let (Some(end), Some(text)) = (end_of(Col::Out), row.out.as_ref()) {
            let mut t = env.text("Out", text, 13.0, 400, "Muted");
            look::ellipsized(&mut t, width(Col::Out) - 4.0);
            c.push(right(t, end, mid));
        }
        if !row.reported && end_of(Col::Score).is_none() {
            // Nothing of their play on this table to wait for.
        } else if !row.reported {
            // Their result has not come: quiet, across the performance.
            let from = end_of(Col::Score).map_or(x + w, |e| e - Col::Score.width());
            let mut t = env.text("Waiting", &m::table_playing(), 13.0, 400, "Faint");
            look::ellipsized(&mut t, (x + w - from).max(60.0));
            c.push(left(t, from + 8.0, mid));
        } else {
            number(&mut c, "Score", &row.score, Col::Score, color);
            if let Some(end) = end_of(Col::Grade)
                && !row.grade.is_empty()
            {
                // A grade of stars (the system's faces: about an em
                // each) smaller, so four fit.
                let size = if row.grade.contains('★') {
                    11.0
                } else {
                    14.0
                };
                let mut g = env.text("Grade", &row.grade, size, 700, "Gold");
                look::ellipsized(&mut g, Col::Grade.width() - 4.0);
                c.push(right(g, end, mid));
            }
            if let Some(end) = end_of(Col::Life)
                && !row.life.is_empty()
            {
                let mut l = env.text("Life", &row.life, 13.0, 400, "Muted");
                look::ellipsized(&mut l, width(Col::Life) - 4.0);
                c.push(right(l, end, mid));
            }
            if let Some(combo) = row.combo {
                number(&mut c, "Combo", &combo.to_string(), Col::Combo, "Muted");
            }
            if let Some((sent, taken, shocks)) = row.attacks {
                number(&mut c, "Sent", &sent.to_string(), Col::Sent, "Muted");
                number(&mut c, "Taken", &taken.to_string(), Col::Taken, "Muted");
                number(&mut c, "Shocks", &shocks.to_string(), Col::Shocks, "Muted");
            }
            if let Some(end) = end_of(Col::Judgments)
                && !row.tiers.is_empty()
            {
                c.push(strip(
                    env,
                    "Strip",
                    &tiers,
                    &row.tiers,
                    [end, mid],
                    width(Col::Judgments) - 12.0,
                ));
                if two {
                    c.push(counts(
                        env,
                        "Counts",
                        &tiers,
                        row,
                        [end, mid + 18.0],
                        x + w - counts_from,
                    ));
                }
            }
        }
        line_actors.push(frame(&id, c));
    }
    // Sliding where lines do not all fit: those coming in or leaving cut
    // at the window's edges.
    if moving && more {
        let mut lines = frame("Stand.Lines", line_actors);
        lines.clip = Some([x - 16.0, top, x + w + 16.0, top + shown as f32 * row_h]);
        out.push(lines);
    } else {
        out.extend(line_actors);
    }
    let mut ry = top + shown as f32 * row_h;
    let mut more_at = None;
    if more {
        let below = rows.len() - first - shown;
        more_at = Some((ry + row_h / 2.0, row_h, below > 0));
        let text = if below > 0 {
            m::panel_more_below(below)
        } else {
            m::panel_more_above(first)
        };
        out.push(left(
            env.text("Stand.More", &text, 12.0, 400, "Faint"),
            name_x,
            ry + row_h / 2.0,
        ));
        ry += row_h;
    }
    if detail {
        // The exact counts of the line pointed at (the local player's
        // otherwise, else the first with any).
        let chosen = pointed
            .and_then(|id| rows.iter().find(|row| row.id == id.0))
            .or_else(|| rows.iter().find(|row| row.me && !row.tiers.is_empty()))
            .or_else(|| rows.iter().find(|row| !row.tiers.is_empty()));
        let dy =
            (top + shown as f32 * row_h + if more { row_h } else { 0.0 }) + DETAIL_H / 2.0 + 2.0;
        if let Some(row) = chosen.filter(|row| !row.tiers.is_empty()) {
            let mut c = Vec::new();
            let mut name = env.text("", &row.name, 12.0, 600, "Muted");
            look::ellipsized(&mut name, w * 0.3);
            c.push(left(name, name_x, dy));
            c.push(counts(
                env,
                "Detail.Counts",
                &tiers,
                row,
                [x + w, dy],
                w * 0.66,
            ));
            out.push(frame("Stand.Detail", c));
        }
        ry += DETAIL_H;
    }
    // The player's own attacks, summed up.
    if !summary.is_empty() {
        ry += 6.0;
        for (k, line) in summary.iter().enumerate() {
            let mut t = env.text(&format!("Stand.Battle{k}"), line, 12.0, 400, "Muted");
            look::ellipsized(&mut t, w - 28.0);
            out.push(left(t, name_x, ry + SUMMARY_LINE / 2.0));
            ry += SUMMARY_LINE;
        }
    }
    if let Some((draw, from, line)) = named_at {
        let bottom = height.map_or(ry, |h| y + h + summary_h);
        let within = [top - HEAD_H, bottom, x + w];
        out.extend(names_card(env, draw, &table.marks, from, line, within));
    }
    Drawn {
        height: ry - y,
        shown,
        first,
        more: more_at,
        icons,
    }
}

impl StageMode {
    /// The view's move to the Standings made (round RT): by itself, at
    /// the slide's start, or at once by a press.
    fn move_to_standings(&mut self) {
        self.auto = Auto::Done;
        self.tab = Tab::Standings;
        self.first = 0;
    }

    /// The order the standings slide from and how far their reorder has
    /// come at the screen's age `age`.
    fn moment(&self, age: f32) -> (Option<&[ParticipantId]>, Moment) {
        match &self.reorder {
            Reorder::Before => (None, Moment::BEFORE),
            Reorder::Moving { at, from, full } => {
                let t = f64::from(age - at);
                let moment = if *full {
                    Moment::at(t, &self.timing)
                } else {
                    Moment::sliding(t, &self.timing)
                };
                (Some(from.as_slice()), moment)
            }
            Reorder::After { .. } => (None, Moment::AFTER),
        }
    }
}

impl ResultsScreen {
    /// A stage of `room`'s results (feedback round B): the panels' place
    /// holds the Standings and Graphs tabs.
    pub fn with_room(mut self, room: SharedRoom, stage: StageId) -> ResultsScreen {
        // The last stage's results open on the standings: the match's
        // result is there.
        let table = room.borrow().stage_table(stage);
        let split = split_setting();
        let tab = opening(table.as_ref(), false, split);
        // The stage shown first moves to the standings by itself (round
        // RT), where there are both.
        let auto = auto_from(table.as_ref(), tab, split);
        // Its grade revealed as a play's is (round SR; the screen's
        // `reveal`, a play just finished, drawn still under reduced
        // motion on the same schedule),
        // the standings opening on the match before the stage.
        self.stage = Some(StageMode {
            room,
            stage,
            tab,
            seen: None,
            pointed: None,
            first: 0,
            time: 0.0,
            watched: false,
            quit_at: None,
            back: None,
            going: false,
            reorder: Reorder::Before,
            skipped: false,
            skip_known: None,
            voiced: (false, false),
            timing: ReorderTiming::from_env(&self.env),
            split,
            auto,
            icons: None,
            mark_hover: None,
            marks_focused: false,
            icons_drawn: Cell::new(false),
        });
        self
    }

    /// The player left the stage's play by the browser's Back (the web:
    /// the stage forfeited, watched on to these results): the room's
    /// question is asked over them once they are up ("Leave the room?",
    /// saying first that the stage was left), where leaving the room
    /// costs something (an online room; practice is never asked). Stay
    /// keeps these results (the forfeit is not undone); Leave leaves the
    /// room through `shell`, as the room's song select's Back does.
    pub fn after_back(mut self, shell: crate::screens::room::RoomShell) -> ResultsScreen {
        if let Some(sm) = &mut self.stage {
            sm.back = Some((shell, false));
        }
        self
    }

    /// Whether closing the game from a stage's results asks first
    /// ([`crate::Screen::guards_leaving`]): leaving the room costs
    /// something (Back here only goes back to the room).
    pub(super) fn stage_guards(&self) -> bool {
        self.stage
            .as_ref()
            .is_some_and(|sm| sm.quit_at.is_none() && sm.room.borrow().leave_cost().is_some())
    }

    /// The window asked to close on a stage's results: asked ("Leave the
    /// room?", saying first that the stage was left where the player
    /// left its play: a close request during the play forfeits the stage
    /// and comes here), and the game quit once the room is told if the
    /// player says Leave.
    pub(super) fn stage_message(&mut self, msg: &crate::Message, cx: &mut Cx) {
        use crate::screens::room;
        let Some(sm) = &mut self.stage else {
            return;
        };
        if !cx.is_current_screen() {
            return;
        }
        // (A watcher who left the stage left no play of their own.)
        let left_stage = self.data.quit && !sm.watched;
        if msg.name == crate::ui::CLOSE_REQUESTED
            && !room::ask_leave_after(&self.env, &sm.room, room::LeaveBy::Quit, left_stage, cx)
        {
            cx.request(crate::UiRequest::Quit);
        }
        if room::left_by(msg) == Some(room::LeaveBy::Back)
            && let Some((shell, _)) = sm.back.clone()
        {
            room::leave_now(&sm.room, &shell, room::LeaveBy::Back, cx);
        }
        if room::left_by(msg) == Some(room::LeaveBy::Quit) {
            sm.quit_at = Some(room::quit_leaving(&sm.room, cx.time()));
        }
        // The due notice's button: back to the room, as the results'
        // own button goes.
        if msg.name == room::DUE_GO {
            sm.going = true;
            self.song_list(cx);
        }
    }

    /// The local player watched this stage (`watch-v0`: they were not in
    /// it): its results have no play of their own. The left side names
    /// the stage's song and its winner where the grade and the judgments
    /// would be, and there is no Graphs tab.
    pub fn watched(mut self) -> ResultsScreen {
        if let Some(sm) = &mut self.stage {
            sm.watched = true;
            let table = sm.room.borrow().stage_table(sm.stage);
            sm.tab = opening(table.as_ref(), true, sm.split);
            // As a player's (review 7: opened on the Stage tab in place of
            // the Graphs chosen, it moves too).
            sm.auto = auto_from(table.as_ref(), sm.tab, sm.split);
        }
        // No grade of their own to reveal: the standings' reorder leads.
        self.reveal = None;
        self
    }

    /// Whether these are a watched stage's results.
    pub(super) fn stage_watched(&self) -> bool {
        self.stage.as_ref().is_some_and(|sm| sm.watched)
    }

    /// The left side of a watched stage's results, from `y` down, `w`
    /// wide: the stage's winner or winners (once the room confirmed it)
    /// under a small heading, a CPU's stars after its name, then that
    /// the viewer watched; where it ends.
    pub(super) fn watched_column(&self, y: f32, w: f32, children: &mut Vec<Actor>) -> f32 {
        let Some(sm) = &self.stage else {
            return y;
        };
        let env = &self.env;
        let r = sm.room.borrow();
        let winners = r
            .stage_table(sm.stage)
            .map(|t| stage_winners_of(&*r, &t))
            .unwrap_or_default();
        let mut ty = y + 8.0;
        if !winners.is_empty() {
            let heading = if winners.len() > 1 {
                m::watched_winners()
            } else {
                m::watched_winner()
            };
            let head = look::tracked(env.text("Watched.Heading", &heading, 12.0, 600, "Faint"), 120);
            children.push(left(head, 0.0, ty));
            ty += 26.0;
            for (i, (name, level)) in winners.iter().enumerate() {
                let stars = level.map(|_| crate::stars::width(14.0) + 10.0).unwrap_or(0.0);
                let mut t = env.text(
                    &format!("Watched.Winner{i}"),
                    &UiText::data(name.clone()),
                    24.0,
                    700,
                    "Gold",
                );
                look::ellipsized(&mut t, (w - stars).max(40.0));
                children.push(left(t, 0.0, ty));
                if let Some(level) = level {
                    children.push(crate::stars::stars_right(
                        env,
                        &format!("Watched.Winner{i}.Stars"),
                        *level,
                        14.0,
                        w,
                        ty,
                    ));
                }
                ty += 32.0;
            }
            ty += 4.0;
        }
        let note = env.text("Watched.Note", &m::watched_note(), 13.0, 400, "Muted");
        children.push(left(note, 0.0, ty));
        ty + 20.0
    }

    /// The tabs there are, in order.
    fn stage_tab_list(&self) -> Vec<Tab> {
        let Some(sm) = &self.stage else {
            return Vec::new();
        };
        let table = sm.room.borrow().stage_table(sm.stage);
        tabs_of(table.as_ref(), sm.watched, sm.split)
    }

    /// The stage's table as the room has it now (built once a drawn
    /// frame, for the tabs and the panel).
    fn stage_table_now(&self) -> Option<StageTable> {
        let sm = self.stage.as_ref()?;
        sm.room.borrow().stage_table(sm.stage)
    }

    /// The tabs' row from `[x, y]`, `w` wide at most, over `table`: each
    /// tab's button, narrower where they would not fit (their words never
    /// smaller).
    fn stage_tabs(
        &self,
        [x, y, w]: [f32; 3],
        table: Option<&StageTable>,
        children: &mut Vec<Actor>,
    ) {
        let Some(sm) = &self.stage else {
            return;
        };
        let env = &self.env;
        let tabs = tabs_of(table, sm.watched, sm.split);
        let labels: Vec<(Tab, String)> =
            tabs.iter().map(|t| (*t, String::from(t.label()))).collect();
        let texts: Vec<f32> = labels
            .iter()
            .map(|(_, l)| look::mono_width(l, 13.0))
            .collect();
        let gaps = 8.0 * labels.len().saturating_sub(1) as f32;
        let natural: f32 = texts.iter().map(|t| (t + 32.0).max(104.0)).sum::<f32>() + gaps;
        // Where they do not fit: the room shared out, each at least its
        // words and a little.
        let pad = if natural <= w {
            None
        } else {
            let words: f32 = texts.iter().sum();
            Some(((w - gaps - words) / labels.len().max(1) as f32).max(16.0))
        };
        let mut tx = x;
        for ((tab, label), text) in labels.iter().zip(&texts) {
            let w = match pad {
                None => (text + 32.0).max(104.0),
                Some(pad) => text + pad,
            };
            let mut b = look::component_or(
                &*env.look,
                "StyleTab",
                "Button",
                &Spec::new([w, TABS_H], label.as_str()).with_items([String::new()]),
            );
            b.name = tab.button().into();
            let w = super::super::extent(&mut b, [w, TABS_H])[0];
            call(&mut b, "xy", &[tx + w / 2.0, y + TABS_H / 2.0]);
            crate::widgets::play(
                &mut b,
                if sm.tab == *tab {
                    "Selected"
                } else {
                    "Available"
                },
            );
            b.finish_tweening();
            children.push(b);
            tx += w + 8.0;
        }
    }

    /// The table of `tab` in a panel at `rect` (`fitted` false: a
    /// phone's, as tall as its lines), over `table`, and the panel's
    /// height.
    fn table_panel(
        &self,
        tab: Tab,
        table: Option<&StageTable>,
        [x, y, w, h]: [f32; 4],
        fitted: bool,
    ) -> (Actor, f32) {
        let name = tab.panel();
        let Some((sm, layout)) = self
            .stage
            .as_ref()
            .and_then(|sm| Some((sm, layout_of(tab, sm.split)?)))
        else {
            return (frame(&format!("Panel.{name}"), Vec::new()), 0.0);
        };
        sm.icons_drawn.set(false);
        let r = sm.room.borrow();
        let Some(table) = table else {
            return (frame(&format!("Panel.{name}"), Vec::new()), 0.0);
        };
        let (top, pad) = (44.0, 14.0);
        let mut content = Vec::new();
        let (from, moment) = sm.moment(self.age);
        // Stats' places stand once the room has confirmed the stage
        // (review 7): its lines never move.
        let moment = if layout == Layout::Stats {
            Moment::AFTER
        } else {
            moment
        };
        // Under the first tab the chat's trouble; under Stats the player's
        // own battle (round RT: moved there from under the standings), then
        // their marks (round A1).
        let lines = match layout {
            Layout::Stats => {
                let mut v = battle_lines(&*r, table);
                v.extend(marks_line(table));
                v
            }
            Layout::Combined | Layout::Stage => chat_lines(table),
            Layout::Match => Vec::new(),
        };
        let marks = (!sm.watched).then(|| MarksDraw {
            look: marks_look(),
            icons: sm.icons,
            named: match (sm.marks_focused, sm.mark_hover) {
                (true, _) => Named::All,
                (false, Some(k)) => Named::One(k),
                (false, None) => Named::None,
            },
        });
        let drawn = standings_at(
            &self.env,
            &*r,
            table,
            [pad, top, w - 2.0 * pad],
            fitted.then_some(h - top - 10.0),
            sm.pointed,
            sm.first,
            from,
            &moment,
            (layout, &lines),
            marks.as_ref(),
            &mut content,
        );
        sm.icons_drawn.set(drawn.icons);
        let note: String = if !table.confirmed {
            m::table_waiting().into()
        } else if table.rules.changed {
            // Played under rules changed during the match: said, with
            // those rules, beside the heading.
            m::table_rules_changed(crate::screens::room::rules_words_in(
                &table.rules,
                Some(table.attacks),
                table.adaptive_offered,
            ))
            .into()
        } else {
            String::new()
        };
        let h = if fitted { h } else { top + drawn.height + 12.0 };
        // The Standings tab's: the match's standings after the stage (as
        // the room's pop-up names them).
        let title: String = if layout == Layout::Match {
            m::standings_title(table.number).into()
        } else {
            m::table_title(usize::from(table.number), usize::from(table.of_shown())).into()
        };
        let panel = self.panel(name, &title, &note, [x, y, w, h], content);
        self.stage_shown
            .set((drawn.first, drawn.shown, table.rows.len(), w - 2.0 * pad));
        *self.stage_lines.borrow_mut() = table.rows.iter().map(|row| row.participant).collect();
        (panel, h)
    }

    /// The panels' place at `rect` for a stage: the tabs, then the
    /// standings or the graphs.
    pub(super) fn stage_panels(&self, [x, y, w, h]: [f32; 4]) -> Actor {
        let mut children = Vec::new();
        let table = self.stage_table_now();
        self.stage_tabs([x, y, w], table.as_ref(), &mut children);
        let rect = [x, y + TABS_H + TABS_GAP, w, h - TABS_H - TABS_GAP];
        match self.stage.as_ref().map(|sm| sm.tab) {
            Some(Tab::Graphs) => children.extend(self.graph_panels(rect)),
            Some(tab) => children.push(self.table_panel(tab, table.as_ref(), rect, true).0),
            None => {}
        }
        frame("Panels", children)
    }

    /// A phone's: the tabs, then the standings or the graphs one under
    /// another, from `[x, y]`, `w` wide; where they end.
    pub(super) fn stage_compact(
        &self,
        [x, y, w]: [f32; 3],
        ph: f32,
        gap: f32,
    ) -> (Vec<Actor>, f32) {
        let mut children = Vec::new();
        let table = self.stage_table_now();
        self.stage_tabs([x, y, w], table.as_ref(), &mut children);
        let mut py = y + TABS_H + TABS_GAP;
        match self.stage.as_ref().map(|sm| sm.tab) {
            Some(Tab::Graphs) => {
                for &kind in self.data.panels() {
                    children.push(self.panel_of(kind, [x, py, w, ph]));
                    py += ph + gap;
                }
            }
            Some(tab) => {
                let (panel, h) = self.table_panel(tab, table.as_ref(), [x, py, w, 0.0], false);
                children.push(panel);
                py += h + gap;
            }
            None => {}
        }
        (children, py)
    }

    /// The tabs' place in the focus walk; after them the local player's
    /// marks where the tab shown draws them as icons (their names shown
    /// while the walk is on them).
    pub(super) fn stage_focusables(&self) -> Vec<Focusable> {
        let mut v: Vec<Focusable> = self
            .stage_tab_list()
            .into_iter()
            .map(|t| Focusable::new(t.button()))
            .collect();
        if self.marks_icons_shown() {
            v.push(Focusable::new(MARKS_FOCUS));
        }
        v
    }

    /// The local player's marks are drawn as icons on the tab shown.
    fn marks_icons_shown(&self) -> bool {
        self.stage
            .as_ref()
            .is_some_and(|sm| sm.tab != Tab::Graphs && sm.icons_drawn.get())
    }

    /// The pages' icon sheet for the marks' icons (round A1), as the screen
    /// builds: in the icons look alone.
    pub(super) fn stage_icons(&mut self, cx: &mut Cx) {
        let Some(sm) = &mut self.stage else {
            return;
        };
        if marks_look() == MarksLook::Icons && sm.icons.is_none() {
            sm.icons = Icon::sheet(&self.env, cx, MARK_ICON * 2.0);
        }
    }

    /// The tab shown changes: the panels built again, the choice kept
    /// for the session.
    fn set_tab(&mut self, tab: Tab, root: &mut Actor, cx: &mut Cx) {
        let Some(sm) = &mut self.stage else {
            return;
        };
        // A press on a tab stops the view's move by itself (round RT),
        // whatever it changes.
        let stopped = matches!(sm.auto, Auto::Pending(_));
        if stopped {
            sm.auto = Auto::Stopped;
        }
        let tabs = tabs_of(
            sm.room.borrow().stage_table(sm.stage).as_ref(),
            sm.watched,
            sm.split,
        );
        if sm.tab == tab || !tabs.contains(&tab) {
            // (Said even where the tab stays.)
            if stopped {
                self.stage_publish();
            }
            return;
        }
        sm.tab = tab;
        sm.first = 0;
        // A mark named under the pointer is forgotten: the Graphs tab
        // hears no hover, so the pointer may have left its icon untold
        // (review 9, F22).
        sm.mark_hover = None;
        CHOSEN.set(tab);
        self.stage_redraw(root, cx);
    }

    /// The stage's part of the screen drawn again (the room changed, the
    /// tab, the line pointed at), and said.
    fn stage_redraw(&mut self, root: &mut Actor, cx: &mut Cx) {
        self.stage_draw(root);
        // The focus stays on a tab's button, by its name.
        let _ = cx;
        self.stage_publish();
    }

    /// The stage's part of the screen drawn again (each frame of the
    /// standings' reorder too).
    fn stage_draw(&mut self, root: &mut Actor) {
        if self.compact {
            let (_, _, m) = self.compact_bars();
            let view_w = self.screen[0] - 2.0 * m;
            let (mut content, content_h) = self.compact_content(view_w);
            self.content_h = content_h;
            self.scroll = self.scroll.min(self.max_scroll());
            call(&mut content, "y", &[-self.scroll]);
            if let Some(old) = hit::find_mut(root, "ResultsContent") {
                super::super::refill(old, content);
                call(old, "y", &[-self.scroll]);
            }
        } else {
            let (_, panels, _) = self.places();
            let fresh = self.stage_panels(panels);
            if let Some(old) = hit::find_mut(root, "Panels") {
                super::super::refill(old, fresh);
            }
        }
    }

    /// The standings' reorder moves on (round SR): it begins once the
    /// grade has landed (at once where nothing was revealed) and the room
    /// has confirmed the stage, whichever tab shows (review 7); at the end at once where
    /// a press skipped, under reduced motion (once the grade has landed, at
    /// the same moment as with motion), or once over. At rest, a
    /// change of the room's order slides the rows again, nothing else.
    /// Whether it drew.
    fn stage_reorder(&mut self, changed: bool, root: &mut Actor) -> bool {
        let (age, landed, reduced) = (self.age, self.landed, self.env.reduced());
        let mut cues = Vec::new();
        let Some(sm) = &mut self.stage else {
            return false;
        };
        let table = |sm: &StageMode| sm.room.borrow().stage_table(sm.stage);
        let next = match &sm.reorder {
            // (Review 7: whichever tab shows, the tables showing where it
            // is when looked at; round RT's view moving from the Stage tab
            // to the Standings for the slide.)
            Reorder::Before if landed => match table(sm).filter(|t| t.confirmed) {
                Some(t) if sm.skipped || reduced => Some(Reorder::After { drawn: ids(&t) }),
                Some(t) => Some(Reorder::Moving {
                    at: age,
                    from: t
                        .order_before()
                        .into_iter()
                        .map(|k| t.rows[k].participant)
                        .collect(),
                    full: true,
                }),
                None => None,
            },
            // Over: at rest, whether or not the room still has its table
            // (a press after it is never taken as a skip).
            Reorder::Moving { .. } if sm.moment(age).1.done => Some(Reorder::After {
                drawn: table(sm).map(|t| ids(&t)).unwrap_or_default(),
            }),
            Reorder::After { drawn } if changed => match table(sm) {
                Some(t) if ids(&t) != *drawn => Some(if reduced {
                    Reorder::After { drawn: ids(&t) }
                } else {
                    Reorder::Moving {
                        at: age,
                        from: drawn.clone(),
                        full: false,
                    }
                }),
                _ => None,
            },
            _ => None,
        };
        // The announcer's lines of it (plan `announcer-revamp`, 2.21): as
        // the whole reorder's points come in and its rows begin to slide,
        // or both at once at the end at once.
        match (&sm.reorder, &next) {
            (Reorder::Before, Some(Reorder::After { .. })) => {
                cues.push(if sm.skip_known == Some(true) {
                    StandingCue::Skipped
                } else {
                    StandingCue::AtOnce
                });
                sm.voiced = (true, true);
            }
            (Reorder::Before, Some(Reorder::Moving { .. })) => {}
            (Reorder::Moving { at, full: true, .. }, _) => {
                let t = f64::from(age - at);
                if !sm.voiced.0 && t >= sm.timing.delay {
                    sm.voiced.0 = true;
                    cues.push(StandingCue::Points);
                }
                if !sm.voiced.1 && t >= sm.timing.slide_from() {
                    sm.voiced.1 = true;
                    cues.push(StandingCue::Rows);
                }
            }
            _ => {}
        }
        // The view's move to the Standings (round RT): its clock begins
        // with the reorder's, at once where a press skipped it; it moves at
        // the slide's start (under reduced motion when the slide would
        // have begun), never later than the announcer's line of it.
        let mut switched = false;
        if sm.auto == Auto::Pending(None) {
            match (&sm.reorder, &next) {
                (Reorder::Before, Some(Reorder::Moving { at, .. })) => {
                    sm.auto = Auto::Pending(Some(*at))
                }
                (Reorder::Before, Some(Reorder::After { .. })) if sm.skipped => switched = true,
                (Reorder::Before, Some(Reorder::After { .. })) => {
                    sm.auto = Auto::Pending(Some(age))
                }
                _ => {}
            }
        }
        if let Auto::Pending(Some(from)) = sm.auto
            && f64::from(age - from) >= sm.timing.slide_from()
        {
            switched = true;
        }
        if switched {
            sm.move_to_standings();
        }
        // (Drawn each frame where a table it moves shows: not the graphs,
        // nor Stats, whose places stand once the stage is confirmed.)
        let moving = matches!(sm.reorder, Reorder::Moving { .. })
            && matches!(sm.tab, Tab::Stage | Tab::Standings);
        let stepped = next.is_some() || switched;
        if let Some(next) = next {
            sm.reorder = next;
        }
        for cue in cues {
            self.tell_standing(cue);
        }
        if moving || stepped {
            self.stage_draw(root);
            if stepped {
                self.stage_publish();
            }
        }
        moving || stepped
    }

    /// Whether the view's move to the Standings is on its clock (round
    /// RT): frames keep coming for it, under reduced motion too.
    pub(super) fn stage_auto_due(&self) -> bool {
        self.stage
            .as_ref()
            .is_some_and(|sm| matches!(sm.auto, Auto::Pending(Some(_))))
    }

    /// A press on a tab or a key that changes it (round RT), where the
    /// view's move to the Standings is still to come: it stops the move,
    /// and says so (true).
    pub(super) fn stage_tab_press(&mut self, input: &Input, cx: &Cx) -> bool {
        let Some(sm) = &mut self.stage else {
            return false;
        };
        if !matches!(sm.auto, Auto::Pending(_)) {
            return false;
        }
        let on_tab = |name: &str| Tab::of_button(name).is_some();
        let tab = match input {
            Input::Menu {
                action,
                repeat: false,
                ..
            } => match action {
                MenuAction::Previous | MenuAction::Next => true,
                MenuAction::Left | MenuAction::Right => cx.menu_from_keyboard(),
                _ => false,
            },
            Input::Activate { name } => on_tab(name),
            Input::Pointer {
                target: Some(t),
                gesture: crate::Gesture::Press,
                ..
            } => Tab::ALL.iter().any(|tab| t.within(tab.button())),
            _ => false,
        };
        if tab {
            sm.auto = Auto::Stopped;
            // Said even where the tab stays (Left on the first).
            self.stage_publish();
        }
        tab
    }

    /// Whether the standings are moving (their reorder).
    pub(super) fn stage_moving(&self) -> bool {
        self.stage
            .as_ref()
            .is_some_and(|sm| matches!(sm.reorder, Reorder::Moving { .. }))
    }

    /// Whether the standings are not at rest: moving, or the view's move
    /// to them on its clock ([`Self::stage_moving`],
    /// [`Self::stage_auto_due`]).
    pub(super) fn stage_busy(&self) -> bool {
        self.stage_moving() || self.stage_auto_due()
    }

    /// The standings at their end at once (round SR): a press that
    /// skipped the reveal, the reorder or the view's move still due, or
    /// another screen over the results; whether they were moving (or the
    /// view moved).
    pub(super) fn stage_skip(&mut self, root: &mut Actor) -> bool {
        let Some(sm) = &mut self.stage else {
            return false;
        };
        sm.skipped = true;
        if sm.skip_known.is_none() {
            let known = sm
                .room
                .borrow()
                .stage_table(sm.stage)
                .is_some_and(|t| t.confirmed);
            sm.skip_known = Some(known);
        }
        if !matches!(sm.reorder, Reorder::Moving { .. }) {
            // At rest, the view's move still on its clock (under reduced
            // motion, before the plain change of tab): made now, as with
            // motion (review 7).
            if !matches!(sm.auto, Auto::Pending(Some(_))) {
                return false;
            }
            sm.move_to_standings();
            self.stage_draw(root);
            self.stage_publish();
            return true;
        }
        // A press during the reorder: what the announcer says of it
        // fades, and nothing more of it is said (2.14, item 23).
        if matches!(sm.reorder, Reorder::Moving { full: true, .. }) {
            sm.voiced = (true, true);
            self.tell_standing(StandingCue::Pressed);
        }
        let Some(sm) = &mut self.stage else {
            return false;
        };
        let drawn = sm
            .room
            .borrow()
            .stage_table(sm.stage)
            .map(|t| ids(&t))
            .unwrap_or_default();
        sm.reorder = Reorder::After { drawn };
        // Its end at once: the view on the Standings, where it was moving
        // to (round RT; a press on a tab stopped it before this).
        if matches!(sm.auto, Auto::Pending(_)) {
            sm.move_to_standings();
        }
        self.stage_draw(root);
        self.stage_publish();
        true
    }

    /// The stage's per-frame part: the room's messages taken (an online
    /// room's reports come while the results show), the standings drawn
    /// again when it changed, and the room told its results were shown
    /// once the standings showed them confirmed.
    pub(super) fn stage_update(&mut self, root: &mut Actor, cx: &mut Cx) {
        let Some(sm) = &mut self.stage else {
            return;
        };
        sm.time = cx.time();
        let room = sm.room.clone();
        room.borrow_mut()
            .tick(cx.wall_ms());
        if let Some((_, asked)) = &mut sm.back
            && !*asked
            && cx.is_current_screen()
        {
            *asked = true;
            crate::screens::room::ask_leave_after(
                &self.env,
                &room,
                crate::screens::room::LeaveBy::Back,
                true,
                cx,
            );
        }
        let Some(sm) = &mut self.stage else {
            return;
        };
        if crate::screens::room::quit_due(&room, sm.quit_at, cx.time()) {
            sm.quit_at = None;
            cx.request(crate::UiRequest::Quit);
            return;
        }
        // The focus walk come onto the marks' icons or gone from them
        // (round A1): their names shown or not.
        let focused = cx.focused() == Some(MARKS_FOCUS);
        let refocused = sm.marks_focused != focused;
        sm.marks_focused = focused;
        let version = room.borrow().version();
        let changed = sm.seen.replace(version) != Some(version);
        let (tab, stage) = (sm.tab, sm.stage);
        // The match's standings shown (round RT: a one-stage match's on its
        // Stage tab), or their reorder come to its slide (or its end)
        // whichever tab shows (review 7): seen by the same clock. (The
        // room's cheap reads first: the table is built only while the
        // stage is confirmed and its results unseen.)
        let unseen = {
            let r = room.borrow();
            r.unseen_results().is_some() && r.stage_confirmed(stage)
        };
        if unseen
            && (tab == Tab::Standings
                || sm.voiced.1
                || (tab == Tab::Stage
                    && room
                        .borrow()
                        .stage_table(stage)
                        .is_some_and(|t| one_stage(&t))))
        {
            // Seen here: song select does not pop the standings up again.
            room.borrow_mut().results_shown();
        }
        // The standings' reorder (round SR), else the room's change drawn.
        let drew = self.stage_reorder(changed, root);
        if drew {
            if changed {
                self.stage_publish();
            }
        } else if changed || refocused {
            self.stage_redraw(root, cx);
        }
        // The room's next stage is due while the player is still here:
        // told over these results as over Options ([`room::DueDialog`];
        // the maintainer, 2026-11-15: "Tell them the same way"), its
        // button going back to the room, where the stage's prompt opens.
        let going = self.stage.as_ref().is_some_and(|sm| sm.going);
        if cx.is_current_screen() && !cx.notices_wait() && !going {
            use crate::screens::room;
            let go: room::DueGo = Rc::new(|cx| cx.broadcast(crate::Message::new(room::DUE_GO)));
            if let Some(notice) = room::DueDialog::due(&self.env, &room, go) {
                cx.overlay(notice, true);
            }
        }
    }

    /// When to look at the room again while nothing moves.
    pub(super) fn stage_wake_at(&self) -> Option<f64> {
        self.stage.as_ref().map(|sm| sm.time + 0.1)
    }

    /// The shell's announcer told of the local player's standing
    /// ([`ResultsActions::standing`]), from the room's confirmed table;
    /// nothing for someone who watched the stage.
    fn tell_standing(&self, cue: StandingCue) {
        let Some(tell) = self.actions.standing.clone() else {
            return;
        };
        let Some(sm) = self.stage.as_ref().filter(|sm| !sm.watched) else {
            return;
        };
        let standing = {
            let r = sm.room.borrow();
            r.stage_table(sm.stage)
                .filter(|t| t.confirmed)
                .and_then(|t| standing_of(&t, r.me()))
        };
        if let Some(st) = standing {
            tell(cue, st);
        }
    }

    /// Says what the stage's standings show (`ThemeState::stage`).
    pub(super) fn stage_publish(&self) {
        let view = self.stage.as_ref().and_then(|sm| {
            let r = sm.room.borrow();
            let table = r.stage_table(sm.stage)?;
            // The columns as the table was last drawn (the standings'
            // width; the wide layout's before it is).
            let w = match self.stage_shown.get().3 {
                w if w > 0.0 => w,
                _ => self.places().1[2] - 28.0,
            };
            let shown = Shown {
                tab: sm.tab,
                watched: sm.watched,
                split: sm.split,
                auto: sm.auto,
                reorder: sm.reorder.name(),
            };
            Some(view_in(&*r, &table, w, shown))
        });
        self.env.state.borrow_mut().stage = view;
    }

    /// The footer's hints for the tabs: a keyboard's and a controller's,
    /// where there are tabs to change (a watched stage's too since round
    /// RT: Stage, Standings, maybe Stats).
    pub(super) fn stage_hint(&self) -> Option<UiText> {
        (self.stage_tab_list().len() > 1).then(m::results_hint_tabs)
    }

    /// The stage's input: Left and Right (a keyboard's) and the shoulders
    /// change the tab; a tab's button; the pointer over a line; Up, Down
    /// and the wheel where the lines do not all fit.
    pub(super) fn stage_input(
        &mut self,
        input: &Input,
        root: &mut Actor,
        cx: &mut Cx,
    ) -> Option<Handled> {
        let sm = self.stage.as_ref()?;
        let tab = sm.tab;
        let table = tab != Tab::Graphs;
        match input {
            Input::Menu { action, .. } => {
                let tabs = self.stage_tab_list();
                let at = tabs.iter().position(|t| *t == tab).unwrap_or(0);
                let back = tabs[at.saturating_sub(1)];
                let on = tabs[(at + 1).min(tabs.len() - 1)];
                let to = match action {
                    MenuAction::Previous => back,
                    MenuAction::Next => on,
                    MenuAction::Left if cx.menu_from_keyboard() => back,
                    MenuAction::Right if cx.menu_from_keyboard() => on,
                    MenuAction::Up | MenuAction::Down
                        if cx.menu_from_keyboard() && !self.compact && table =>
                    {
                        let by = if *action == MenuAction::Down { 1 } else { -1 };
                        return self.stage_scroll(by, root, cx).then_some(Handled::Yes);
                    }
                    _ => return None,
                };
                self.set_tab(to, root, cx);
                Some(Handled::Yes)
            }
            Input::Activate { name } if Tab::of_button(name).is_some() => {
                let to = Tab::of_button(name).unwrap_or(tab);
                self.set_tab(to, root, cx);
                // The focus back on the bar's button: Enter after a tap on
                // a tab goes back to the room, not to the tab again.
                cx.focus("SongList");
                Some(Handled::Yes)
            }
            Input::Wheel {
                target: Some(t),
                delta,
                ..
            } if !self.compact && table && t.within(&format!("Panel.{}", tab.panel())) => {
                self.stage_scroll(crate::screens::wheel_step(*delta), root, cx);
                Some(Handled::Yes)
            }
            // A tap on the marks' icons puts the focus walk on them (their
            // names shown), as on anything it stops at; a second takes it
            // off them.
            Input::Pointer {
                target: Some(t),
                gesture: Gesture::Tap,
                ..
            } if sm.marks_focused && t.within(MARKS_FOCUS) => {
                cx.focus("SongList");
                Some(Handled::Yes)
            }
            Input::Hover { target } if table => {
                // (A phone's lines are never pointed at: no counts' line.)
                let row = target.as_ref().filter(|_| !self.compact).and_then(|t| {
                    t.chain
                        .iter()
                        .find_map(|n| n.strip_prefix("Stand")?.parse::<usize>().ok())
                });
                // A mark's icon (round A1): its name shown. A chip names
                // nothing under the pointer, so it is no hover to draw.
                let mark = target
                    .as_ref()
                    .filter(|_| marks_look() == MarksLook::Icons)
                    .and_then(|t| {
                        t.chain
                            .iter()
                            .find_map(|n| n.strip_prefix("Mark")?.parse::<usize>().ok())
                    });
                let pointed = row.and_then(|k| self.stage_lines.borrow().get(k).copied());
                if let Some(sm) = &mut self.stage
                    && (sm.pointed != pointed || sm.mark_hover != mark)
                {
                    sm.pointed = pointed;
                    sm.mark_hover = mark;
                    self.stage_redraw(root, cx);
                }
                None
            }
            _ => None,
        }
    }

    /// The lines scrolled by `by`, where they do not all fit; whether
    /// they moved.
    fn stage_scroll(&mut self, by: i32, root: &mut Actor, cx: &mut Cx) -> bool {
        let (first, shown, len, _) = self.stage_shown.get();
        let last = len.saturating_sub(shown);
        let to = (first as i64 + i64::from(by)).clamp(0, last as i64) as usize;
        let Some(sm) = &mut self.stage else {
            return false;
        };
        if to == sm.first && to == first {
            return false;
        }
        sm.first = to;
        self.stage_redraw(root, cx);
        true
    }
}

/// `me`'s standing in the confirmed table `t`, for the announcer
/// ([`Standing`]): none where they have no place in it.
fn standing_of(t: &crate::state::room::StageTable, me: ParticipantId) -> Option<Standing> {
    let row = t.rows.iter().find(|r| r.participant == me)?;
    let place = row.placement.as_ref()?.place;
    let after = row.rank?;
    let others = || t.rows.iter().filter(|r| r.participant != me);
    Some(Standing {
        place,
        shared: others().any(|r| r.placement.as_ref().is_some_and(|p| p.place == place)),
        before: row.rank_before,
        after,
        after_shared: others().any(|r| r.rank == Some(after)),
        final_stage: t.result.is_some(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each column's width in each table's layout, with and without
    /// attacks (what the drops and the drawing both read).
    #[test]
    fn the_columns_keep_their_widths() {
        let cols = [
            Col::Award,
            Col::Total,
            Col::Place,
            Col::Score,
            Col::Grade,
            Col::Life,
            Col::Combo,
            Col::Judgments,
            Col::Sent,
            Col::Taken,
            Col::Shocks,
            Col::Chart,
            Col::Out,
            Col::Earlier(1),
        ];
        let mut got = Vec::new();
        for layout in [
            Layout::Combined,
            Layout::Stage,
            Layout::Match,
            Layout::Stats,
        ] {
            for attacks in [false, true] {
                let w: Vec<String> = cols
                    .iter()
                    .map(|c| c.width_in(layout, attacks).to_string())
                    .collect();
                got.push(format!("{layout:?} {attacks}: {}", w.join(" ")));
            }
        }
        assert_eq!(
            got,
            [
                "Combined false: 54 50 52 82 52 80 52 96 34 40 46 160 104 40",
                "Combined true: 54 50 52 82 52 70 52 72 34 40 46 160 104 40",
                "Stage false: 54 50 52 82 52 80 52 96 34 40 46 160 104 40",
                "Stage true: 54 50 52 82 52 70 52 72 34 40 46 160 104 40",
                "Match false: 54 58 52 82 52 80 52 96 34 40 46 160 104 40",
                "Match true: 54 58 52 82 52 70 52 72 34 40 46 160 104 40",
                "Stats false: 54 50 52 82 52 80 52 96 64 64 64 160 104 40",
                "Stats true: 54 50 52 82 52 70 52 72 64 64 64 160 104 40",
            ]
        );
    }

    /// The player's line makes room for their marks (its name moved up,
    /// its counts moved on) only where one shows (review 9, F28): at any
    /// width, tall or short, either a mark or the count of those dropped
    /// is drawn, or the line is what it is without marks. The latter only
    /// beside a chart's mark, which has the line under the name already:
    /// the name's room always holds a count's chip or an icon, and a tall
    /// line's has more.
    #[test]
    fn a_line_never_makes_room_for_marks_that_do_not_fit() {
        use crate::screens::results_stage_tests::{Went, descending, play, practice_with};
        let env = crate::screens::test_kit::env();
        let (mut some, mut none) = (0, 0);
        for (stepped, large) in [(false, false), (false, true), (true, false), (true, true)] {
            let how = |i: usize| {
                let mut w: Went = descending(i);
                if stepped {
                    w.detail.chart = Some("Challenge".into());
                    w.detail.harder = true;
                }
                if large {
                    w.detail.tiers = vec![8_888; 7];
                }
                w
            };
            let room = practice_with(3, 3, true);
            let order = play(&room, &[&[0], &[1], &[2], &[3]], &how);
            let r = room.borrow();
            let bare = r.stage_table(order.stage).expect("its table");
            // The player's line, drawn.
            let line = |marks: &[BattleMark], look, layout, w: f32, h| {
                let table = StageTable {
                    marks: marks.to_vec(),
                    ..bare.clone()
                };
                let draw = MarksDraw {
                    look,
                    icons: None,
                    named: Named::None,
                };
                let mut out = Vec::new();
                standings_at(
                    &env,
                    &*r,
                    &table,
                    [0.0, 0.0, w],
                    h,
                    None,
                    0,
                    None,
                    &Moment::AFTER,
                    (layout, &[]),
                    Some(&draw),
                    &mut out,
                );
                let root = frame("", out);
                let path = hit::find(&root, "Stand0").expect("the player's line");
                hit::actor_at(&root, &path).expect("the line").clone()
            };
            for w in (120..=1300).step_by(20).map(|w| w as f32) {
                for h in [None, Some(130.0), Some(190.0), Some(400.0)] {
                    for layout in [Layout::Stage, Layout::Combined] {
                        let without = line(&[], MarksLook::Chips, layout, w, h);
                        for look in [MarksLook::Chips, MarksLook::Icons] {
                            for marks in [&BattleMark::ALL[..], &BattleMark::ALL[2..3]] {
                                let with = line(marks, look, layout, w, h);
                                let shown = ["Mark0", "Marks.More"]
                                    .iter()
                                    .any(|n| hit::find(&with, n).is_some());
                                let what = format!("{w} {h:?} {layout:?} {look:?} {stepped}");
                                if shown {
                                    some += 1;
                                } else {
                                    none += 1;
                                    assert!(with == without, "{what}: room for nothing");
                                    assert!(stepped, "{what}: none shown");
                                }
                            }
                        }
                    }
                }
            }
        }
        assert!(some > 0 && none > 0, "{some} with a mark, {none} with none");
    }
}
