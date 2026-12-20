//! Results (plan `theme`, drawn in layout A;
//! plan `ui-core`, step 6.1):
//!
//! - **Left**: the song and the chart, the mods, the grade, the score
//!   (money, percent or "—", as the ruleset scores) and EX where the
//!   ruleset has it (`Results.Score`), the lamp or FAILED, under DDI one
//!   quiet line of what the next letter would have taken
//!   (`ResultsData::next_grade`), the ruleset's
//!   tiers with bars (`Results.Judgement`; tiers it does not name are
//!   left out), then holds (under the ruleset's names), hold ticks, mines,
//!   stray presses, max combo, fast and slow, the mean and σ.
//! - **Right**: the main set of the panels the ruleset offers
//!   ([`super::data::PanelSet`]; the other sets wait for a picker): the
//!   timing histogram colored by the
//!   ruleset's windows, life over the song with the gauge's danger line,
//!   offsets over the song with misses marked, and hits short of the best
//!   tier by lane.
//! - **Bottom**: the song offset editor (a millisecond either way, this
//!   play's mean error when it is worth taking, reset), then Again and
//!   Next (round RB: each says what happens next; in code still `Retry`
//!   and `SongList`), plain buttons both; Back in Next's place where the
//!   results were opened from elsewhere (a kept play, a replay, a
//!   summary), Back to room after a stage.
//! - **Keys**: Start activates the focused button (Next at first,
//!   as the mockup and StepMania's evaluation screen have it), Back
//!   (Escape, Backspace, a pad's Back) goes to the songs too; `R` and a
//!   pad's Select (Y; not Tab) play again; Left and Right move the focus
//!   along the bar's buttons. A quit play's grade is QUIT.
//!   Menu input and taps in the first [`SETTLE`] seconds, and repeats of
//!   held keys, are let go. The footer says notes worth saying
//!   (a device changed, the videos stopped).
//!
//! A multiplayer stage's results ([`ResultsScreen::with_room`],
//! `results_stage.rs`) have two tabs in the panels' place: the stage's
//! standings (with the match's result after its last stage) and the
//! graphs.
//!
//! What the buttons do is the shell's ([`ResultsActions`]); without them
//! (the developer route) Next leaves the screen.
//!
//! Replays (plan `play-history`): "Watch replay" (V) where the
//! shell offers it; a replay's results ([`ResultsKind::Replay`]) offer
//! "Watch again" in Again's place, a kept play's ([`ResultsKind::Kept`])
//! its replay and no Again; both are marked REPLAY and say Back.

use ddi_engine::MenuInput as HintAction;
use std::rc::Rc;

use ddi_actor::{Actor, Kind, Rgba, Sprite};

use ddi_l10n::UiText;
use ddi_l10n::msg::results as rm;

use super::data::{BeatGroup, PanelKind, ResultsData, ResultsKind, SongOffset};
use super::{Backdrop, Env, footer, frame, ground, header, left, right};
use crate::graph;
use crate::hit;
use crate::look::{self, Spec, call, named, quad, quad_at, with_alpha};
use crate::nav::{Focusable, MenuAction};
use crate::screen::{Cx, Handled, Input, Screen, Waiting};
use crate::widgets::{part, set_image, set_text};

#[path = "results_stage.rs"]
mod stage_mode;
#[cfg(test)]
pub use stage_mode::{choose_tab, forget_tab, opening_tab};
pub use stage_mode::{StageRowView, StageView, Tab, TableView};
pub(crate) use stage_mode::{
    TableWho, move_lead as stage_move_icon, standings as stage_standings, view_of as stage_view_of,
};

/// What Again or Next does (the play route: a new play of the chart, go
/// on to the songs).
pub type ActionFn = Rc<dyn Fn(&Env, &mut Cx)>;

/// What the settings shortcut activates on the results
/// ([`ResultsScreen::with_settings`]).
const SETTINGS: &str = "Results.Settings";
/// The song offset set (seconds).
pub type OffsetFn = Rc<dyn Fn(f64)>;

/// How the grade landed (round S2a), for the shell's announcer (plan
/// `announcer-revamp`, D3 and D4): the screen's state holds it as the
/// landing's action runs ([`ResultsActions::landed`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Landed {
    /// At the reveal's end, or at once where nothing is revealed.
    #[default]
    Revealed,
    /// A press skipped the reveal.
    Skipped,
    /// Another screen (Settings) opened over the results.
    Covered,
}

/// The local player's standing in a battle stage, as its confirmed
/// standings show it, for the announcer's lines of a stage's end (plan
/// `announcer-revamp`, section 2.21, "A battle stage's end").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Standing {
    /// Their place in the stage, from 1, and whether another shares it.
    pub place: u16,
    pub shared: bool,
    /// Their place in the match before the stage (none on its first
    /// stage) and after it, and whether another shares the one after.
    pub before: Option<u16>,
    pub after: u16,
    pub after_shared: bool,
    /// The match is over with this stage: its final stage.
    pub final_stage: bool,
}

/// When the standings' reorder comes to a stage's lines (the theme's
/// `Standing.*` timing, `results_reorder.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StandingCue {
    /// The stage's points come in: the place in the stage.
    Points,
    /// The rows begin to slide: the change in the standings, or on the
    /// match's final stage the place in the match.
    Rows,
    /// At the end at once, both (reduced motion; the room confirmed the
    /// stage after a press that skipped: they were not known then).
    AtOnce,
    /// At the end at once because a press skipped while the places were
    /// known: neither is said.
    Skipped,
    /// A press during the reorder: what is said fades, nothing more.
    Pressed,
}

/// The shell's announcer told of a stage's standing
/// ([`ResultsActions::standing`]).
pub type StandingFn = Rc<dyn Fn(StandingCue, Standing)>;

/// The shell's part of the screen.
#[derive(Clone, Default)]
pub struct ResultsActions {
    pub retry: Option<ActionFn>,
    pub song_list: Option<ActionFn>,
    /// Watch the play's replay (offered once the play is kept).
    pub replay: Option<ActionFn>,
    pub offset: Option<OffsetFn>,
    /// The grade has landed (round AN: at once where nothing is
    /// revealed; at the reveal's end, under reduced motion too, or the
    /// press that skips it, or another screen over them; how, the
    /// screen's state's `landed`): the shell's announcer says the
    /// results' line now. Called once; and once more, `Covered`, where
    /// another screen opens over them after it (D4: what is said stops).
    pub landed: Option<ActionFn>,
    /// A battle stage's standings came to a line of the announcer's
    /// ([`StandingCue`]): the place in the stage as the points come in,
    /// the standings' change or the place in the match as the rows
    /// slide. Never for someone who watched the stage.
    pub standing: Option<StandingFn>,
}

/// A grade's width at 64 px (the wider word of two) and its zoom in the
/// score box: one word 120 wide at most; two on two lines, each half the
/// box's height at most and up to 190 wide, the score after them. Stars
/// come from the system's fonts (the theme's face leaves them out): about
/// an em each, not a letter's 0.6.
fn grade_fit(grade: &str) -> (f32, f32) {
    let width = |text: &str| {
        text.chars()
            .map(|c| {
                if matches!(c, '★' | '☆') {
                    64.0
                } else {
                    look::mono_width(&c.to_string(), 64.0) * 1.15
                }
            })
            .sum::<f32>()
    };
    match grade.split_once(' ') {
        Some((a, b)) => {
            let full = width(a).max(width(b));
            (full, (190.0 / full.max(1.0)).min(0.45))
        }
        None => {
            let full = width(grade);
            (full, (120.0 / full.max(1.0)).min(1.0))
        }
    }
}

/// The life panel's largest drop is the largest fall within this many
/// seconds (the maintainer's choice: one bad burst, not the lowest point).
pub const DROP_WINDOW: f32 = 4.0;

/// A By beat row's height, logical pixels.
const BEAT_ROW: f32 = 26.0;

/// The offset editor's buttons focus moves through after the bar's.
const OFFSET_BUTTONS: [&str; 4] = ["OffsetDown", "OffsetUp", "UseMean", "ResetOffset"];

/// The gap the bar keeps between its buttons, and between the song
/// timing editor's label and its parts.
const EDITOR_GAP: f32 = 12.0;

/// The song timing editor's second row, upright on a phone: how far
/// under its first, and how much taller the bar is for it.
const EDITOR_ROW: f32 = 52.0;

/// The least room between the editor's value and its −1 and +1.
const VALUE_PAD: f32 = 9.0;

/// The room between −1 and +1 for the offset's value `s` (20 px in the
/// numbers' face, 0.6 of an em a character): 90 as the design has it,
/// wider for a longer value.
fn value_room(s: &str) -> f32 {
    (look::mono_width(s, 24.0) + 2.0 * VALUE_PAD).max(90.0)
}

/// Match this play's words, while this play's mean is not the offset
/// set.
fn mean_label(o: &SongOffset) -> Option<UiText> {
    o.suggested
        .filter(|s| (s - o.current).abs() >= 0.001)
        .map(|s| rm::use_mean(signed((s * 1000.0) as f32, 0)))
}

/// What the song timing editor shows and where
/// ([`ResultsScreen::editor_fit`]).
#[derive(Clone, Copy, Debug, PartialEq)]
struct EditorFit {
    /// Where −1 starts (the label's room).
    controls: f32,
    /// The label's short form.
    short: bool,
    /// Match this play and Reset on a row of their own.
    second_row: bool,
    /// Match this play in the bar (where it is offered).
    mean: bool,
    /// Reset in the bar (where an offset is set).
    reset: bool,
}

impl EditorFit {
    fn row(controls: f32, short: bool, mean: bool, reset: bool) -> EditorFit {
        EditorFit {
            controls,
            short,
            second_row: false,
            mean,
            reset,
        }
    }
}

/// The song timing editor's parts, left to right, and the room each
/// keeps from the one before it on its row.
const EDITOR_PARTS: [(&str, f32); 5] = [
    ("OffsetDown", EDITOR_GAP),
    ("OffsetValue", VALUE_PAD),
    ("OffsetUp", VALUE_PAD),
    ("UseMean", EDITOR_GAP),
    ("ResetOffset", EDITOR_GAP),
];

/// The results' song timing editor placed by its words as measured
/// (`Look::place_measured`, after a frame measured its text): each part
/// on its row moved right, with those after it, as far as the one before
/// it needs, never left of where it was built. The screen builds the row
/// from its own measure of the words (`look::mono_width`, what our faces
/// measure), so this moves nothing where the faces are ours; a face that
/// measures wider (a system's) keeps the label off −1 and the value
/// between its buttons.
pub fn place_measured(root: &mut Actor) {
    let Some(path) = hit::find(root, "OffsetLabel") else {
        return;
    };
    let Some((_, parent)) = path.split_last() else {
        return;
    };
    let Some(bar) = hit::actor_at_mut(root, parent) else {
        return;
    };
    let index = |bar: &Actor, name: &str| bar.children().iter().position(|a| a.name == name);
    let Some(label) = index(bar, "OffsetLabel") else {
        return;
    };
    let extent = |bar: &Actor, i: usize| {
        let b = hit::bounds_deep(bar, &hit::IDENTITY, &[i])?;
        Some((bar.children()[i].current().pos[1], b[2], b[0]))
    };
    // The row and the right edge of the part before.
    let Some((mut row, mut end, _)) = extent(bar, label) else {
        return;
    };
    let mut shift = 0.0;
    for (name, gap) in EDITOR_PARTS {
        let Some(i) = index(bar, name) else {
            continue;
        };
        let Some((y, right, left)) = extent(bar, i) else {
            continue;
        };
        if (y - row).abs() > 0.5 {
            // A row of its own: nothing before it.
            (row, end, shift) = (y, right, 0.0);
            continue;
        }
        shift += (end + gap - (left + shift)).max(0.0);
        if shift > 0.0 {
            let a = &mut bar.children_mut()[i];
            let x = a.current().pos[0] + shift;
            call(a, "x", &[x]);
        }
        end = right + shift;
    }
}

/// Menu input in the first this many seconds is let go: keys and pads
/// still held or mashed as the song ends must not leave or retry.
pub const SETTLE: f32 = 0.6;

pub struct ResultsScreen {
    /// The header's wordmark's clock.
    live: super::Live,
    env: Env,
    data: ResultsData,
    /// Seconds shown.
    age: f32,
    backdrop: Backdrop,
    screen: [f32; 2],
    actions: ResultsActions,
    /// On a phone: one column (two sideways) that scrolls between a bar
    /// on top and the buttons at the bottom; the zoom from the layout
    /// to the screen (upright, 480 wide).
    compact: bool,
    zoom: f32,
    scroll: f32,
    /// The compact content's height, as last built.
    content_h: f32,
    /// The song timing editor's second row's height, as last built
    /// ([`ResultsScreen::editor_extra`]).
    built_extra: f32,
    /// The banner's texture, kept for the content built again.
    banner: Option<u32>,
    /// A multiplayer stage's room: the panels' place holds its tabs
    /// (`results_stage.rs`).
    stage: Option<stage_mode::StageMode>,
    /// The standings as last drawn: the first line, how many, of how
    /// many, and the table's width.
    stage_shown: std::cell::Cell<(usize, usize, usize, f32)>,
    /// Who each of the standings' lines is, as last drawn (`Stand<k>`):
    /// what the pointer is over.
    stage_lines: std::cell::RefCell<Vec<ddi_room::ParticipantId>>,
    /// The grade being revealed (round AN, `results_reveal.rs`), until it
    /// has landed or a press skipped it.
    reveal: Option<Revealing>,
    /// The shell was told the grade landed ([`ResultsActions::landed`]).
    landed: bool,
    /// The shell was told the results were covered (D4), as the grade
    /// landed or after it.
    covered: bool,
    /// A pointer's press skipped the reveal: the rest of its gesture does
    /// nothing else.
    swallow: bool,
    /// The grade's place as built: its `[x, y]` in the score box and the
    /// box's top in the column.
    grade_at: std::cell::Cell<[f32; 3]>,
    /// The screen's age the shell is told the grade landed at, after the
    /// reveal ended by itself (`Reveal.SayAfter` past its end).
    say_at: Option<f32>,
    /// Opens Settings over the results (the settings shortcut, the Mac's
    /// menu item: `Screen::settings_target`), where the shell can.
    settings: Option<ActionFn>,
}

/// A grade being revealed: what it reveals, when, and the grade last put
/// in place.
struct Revealing {
    data: super::data::GradeReveal,
    schedule: super::results_reveal::Schedule,
    timing: super::results_reveal::RevealTiming,
    shown: Option<usize>,
    /// The wheel's tape: the laps, then the ladder.
    tape: Vec<String>,
}

impl ResultsScreen {
    pub fn new(env: Env, data: ResultsData, actions: ResultsActions) -> ResultsScreen {
        // The grade revealed only on a play just finished (a room's stage
        // too, round SR); under reduced motion on the same schedule, drawn
        // still (the maintainer, 2026-12-14: "the same waits";
        // `results_reveal.rs`).
        let timing = super::results_reveal::RevealTiming::from_env(&env);
        let reveal = data
            .reveal
            .clone()
            .filter(|_| matches!(data.kind, ResultsKind::Play | ResultsKind::Stage))
            .map(|r| {
                use super::results_reveal::{Schedule, lap_grades, tape};
                let lap = lap_grades(&r.ladder, timing.lap_grades);
                Revealing {
                    schedule: Schedule::new(r.ladder.len(), r.earned, lap.len(), timing),
                    tape: tape(&r.ladder, &lap, timing.laps),
                    data: r,
                    timing,
                    shown: None,
                }
            });
        ResultsScreen {
            live: Default::default(),
            env,
            data,
            age: 0.0,
            backdrop: Backdrop::with_alpha("Backdrop.Results"),
            screen: super::DESIGN,
            actions,
            compact: false,
            zoom: 1.0,
            scroll: 0.0,
            content_h: 0.0,
            built_extra: 0.0,
            banner: None,
            stage: None,
            stage_shown: Default::default(),
            stage_lines: Default::default(),
            reveal,
            landed: false,
            covered: false,
            say_at: None,
            swallow: false,
            grade_at: Default::default(),
            settings: None,
        }
    }

    /// Settings opened by `open` from the results (the settings shortcut
    /// and the Mac's menu item; the results have no button of theirs).
    pub fn with_settings(mut self, open: ActionFn) -> Self {
        self.settings = Some(open);
        self
    }

    /// Whether the grade is being revealed (tests).
    pub fn revealing(&self) -> bool {
        self.reveal.is_some()
    }

    /// The layout's size and zoom ([`super::compact_fit`]).
    fn place(&mut self, vp: ddi_actor::screen::VirtualScreen) -> bool {
        let (screen, zoom, compact) = super::compact_fit(&self.env, vp);
        let changed = (screen, zoom, compact) != (self.screen, self.zoom, self.compact);
        self.screen = screen;
        self.zoom = zoom;
        self.compact = compact;
        changed
    }

    /// The root for this layout: built, zoomed.
    fn make_root(&mut self, cx: &mut Cx) -> Actor {
        self.banner = self
            .data
            .song
            .banner
            .as_deref()
            .map(|b| cx.texture(b, self.env.metric("Results.Score.Width", 400.0)));
        let mut root = if self.compact {
            self.build_compact(cx)
        } else {
            self.build_tree(cx)
        };
        if self.compact && self.zoom != 1.0 {
            call(&mut root, "zoom", &[self.zoom]);
        }
        // The grade being revealed: as it is now, from the first frame.
        self.paint_reveal(&mut root);
        root
    }

    /// The compact parts: the bar's height on top, the buttons' at the
    /// bottom, the margin.
    fn compact_bars(&self) -> (f32, f32, f32) {
        let (top, bottom, m) = self.compact_bars_base();
        (top, bottom + self.editor_extra(), m)
    }

    /// [`Self::compact_bars`] with the song timing editor on one row.
    fn compact_bars_base(&self) -> (f32, f32, f32) {
        let upright = self.screen[0] < self.screen[1];
        (52.0, if upright { 112.0 } else { 60.0 }, 12.0)
    }

    /// A phone's results: the bar (back, the title, the panel sets), the
    /// content (the score column, then the panels, one under another;
    /// side by side when sideways) scrolling, the buttons.
    fn build_compact(&mut self, cx: &mut Cx) -> Actor {
        let env = self.env.clone();
        let screen = self.screen;
        let [w, h] = screen;
        let (top, bottom, m) = self.compact_bars();
        self.built_extra = self.editor_extra();
        let mut children = vec![ground(&env, screen), self.backdrop.build(&env, screen)];
        let view = [m, top, w - 2.0 * m, h - top - bottom];
        let (mut content, content_h) = self.compact_content(view[2]);
        self.content_h = content_h;
        call(&mut content, "y", &[-self.scroll]);
        let mut clip = frame("ResultsClip", vec![content]);
        clip.clip = Some([-4.0, 0.0, view[2] + 4.0, view[3]]);
        call(&mut clip, "xy", &[view[0], view[1]]);
        children.push(clip);
        children.push(env.component(
            "IconButton",
            "Button",
            &Spec::new([40.0, 40.0], "‹"),
            "Back",
            [m + 20.0, top / 2.0],
        ));
        children.push(super::more_button(&env, [m + 84.0, top / 2.0]));
        if let Some(b) = self.top_replay([m + 130.0, top / 2.0]) {
            children.push(b);
        }

        children.push(self.bottom_bar([m, h - bottom, w - 2.0 * m, bottom]));
        env.state.borrow_mut().hints = Vec::new();
        self.finish_root(children, cx)
    }

    /// The root over `children`, entering, the song's backdrop on it.
    fn finish_root(&mut self, children: Vec<Actor>, cx: &mut Cx) -> Actor {
        let env = self.env.clone();
        let mut root = Actor::new(Kind::Frame(children));
        // The header's row and the tabs from above, the footer and the
        // buttons from below, the score from the left, the panels from
        // the right, the backdrop fading.
        {
            use super::Edge::{Bottom, FooterBar, HeaderBar, Left, None, Right};
            super::transitions(
                &mut root,
                &env,
                &[
                    ("Header", HeaderBar),
                    ("Back", HeaderBar),
                    ("Title", HeaderBar),
                    ("WatchReplay", HeaderBar),
                    ("Footer", FooterBar),
                    ("Bottom", Bottom),
                    ("ScoreColumn", Left),
                    ("Panels", Right),
                    ("ResultsClip", Right),
                    ("Backdrop", None),
                ],
            );
        }
        if let Some(src) = self.data.song.backdrop().map(str::to_string) {
            self.backdrop.set(Some(&src), &mut root, cx, &env);
            // At once: the backdrop fades in with the screen, not after
            // it.
            if let Some(b) = hit::find_mut(&mut root, "Backdrop") {
                b.finish_tweening();
                for c in b.children_mut() {
                    c.finish_tweening();
                }
            }
        }
        root
    }

    /// The scrolling content `w` wide, and its height.
    fn compact_content(&self, w: f32) -> (Actor, f32) {
        let env = &self.env;
        let sideways = self.screen[0] >= self.screen[1];
        let gap = 16.0;
        let score_w = if sideways { (w * 0.44).min(380.0) } else { w };
        let (score, score_h) = self.score_column_sized([0.0, 0.0, score_w]);
        let mut children = vec![score];
        let kinds = self.data.panels();
        let (px, pw, mut py) = if sideways {
            (score_w + gap, w - score_w - gap, 0.0)
        } else {
            (0.0, w, score_h + gap)
        };
        let ph = if sideways { 190.0 } else { 200.0 };
        if self.stage.is_some() {
            // A stage's: its tabs, then the standings or the graphs.
            let (parts, end) = self.stage_compact([px, py, pw], ph, gap);
            children.extend(parts);
            py = end;
        } else {
            for &kind in kinds {
                children.push(self.panel_of(kind, [px, py, pw, ph]));
                py += ph + gap;
            }
        }
        let mut end = py.max(score_h);
        // What is worth saying, under it all.
        for (i, line) in self
            .data
            .notes
            .iter()
            .flat_map(|n| super::dialog::wrap_lines(n, w, 13.0))
            .enumerate()
        {
            let t = env.text(&format!("Note{i}"), &line, 13.0, 400, "Muted");
            children.push(left(t, 0.0, end + 10.0));
            end += 18.0;
        }
        let height = end + 16.0;
        (frame("ResultsContent", children), height)
    }

    /// How far the content scrolls: its height (as last built; it
    /// changes only with what builds it again) past the view's.
    fn max_scroll(&self) -> f32 {
        let (top, bottom, _) = self.compact_bars();
        (self.content_h - (self.screen[1] - top - bottom)).max(0.0)
    }

    fn scroll_by(&mut self, dy: f32, root: &mut Actor) {
        if !self.compact {
            return;
        }
        let to = (self.scroll + dy).clamp(0.0, self.max_scroll());
        if to != self.scroll {
            self.scroll = to;
            if let Some(c) = hit::find_mut(root, "ResultsContent") {
                call(c, "y", &[-self.scroll]);
            }
            self.env.state.borrow_mut().scroll = self.scroll;
        }
    }

    /// The data shown (the offset and the panels as changed).
    pub fn data(&self) -> &ResultsData {
        &self.data
    }

    /// The design's places: the score column's left, the panels' rect, the
    /// bottom bar's top.
    fn places(&self) -> ([f32; 3], [f32; 4], f32) {
        let env = &self.env;
        let [w, h] = self.screen;
        let design_w = env.metric("Design.Width", 1280.0);
        let panels_x = w - (design_w - env.metric("Results.Panels.X", 464.0));
        let panels_w = env.metric("Results.Panels.Width", 784.0);
        let bar_y = h - (env.metric("Design.Height", 720.0) - env.metric("Results.Bar.Y", 584.0));
        (
            [
                env.metric("Margin", 32.0),
                84.0,
                env.metric("Results.Score.Width", 400.0),
            ],
            [panels_x, 84.0, panels_w, bar_y - 24.0 - 84.0],
            bar_y,
        )
    }

    fn build_tree(&mut self, cx: &mut Cx) -> Actor {
        let env = self.env.clone();
        let screen = self.screen;
        let (left_col, panels, bar_y) = self.places();
        let mut children = vec![ground(&env, screen), self.backdrop.build(&env, screen)];
        children.push(self.score_column_sized(left_col).0);
        children.push(self.panels_actor(panels));
        children.push(self.bottom_bar([panels[0], bar_y, panels[2], 76.0]));
        children.push(header(&env, cx, screen[0], &rm::title()));
        children.push(super::more_button(&env, [screen[0] - 64.0, 32.0]));
        if let Some(b) = self.top_replay([panels[0], 32.0]) {
            children.push(b);
        }
        // A summary's notes are in the graphs' place.
        let note = if self.data.kind == ResultsKind::Summary {
            String::new()
        } else {
            self.data.notes.join(" · ")
        };
        let (song_list, retry, watch_again, watch_replay, activate, more) = (
            self.song_list_label(),
            rm::again(),
            rm::watch_again(),
            rm::watch_replay(),
            rm::activate(),
            ddi_l10n::msg::common::more(),
        );
        let tabs = self.stage_hint();
        let mut hints: Vec<(&[&str], &str)> = vec![(&["ENTER"], &song_list)];
        if let Some(tabs) = &tabs {
            hints.push((&["←", "→"], tabs));
        }
        match self.data.kind {
            ResultsKind::Play => hints.push((&["R"], &retry)),
            ResultsKind::Replay => hints.push((&["R"], &watch_again)),
            ResultsKind::Kept | ResultsKind::Stage | ResultsKind::Summary => {}
        }
        if self.actions.replay.is_some() && self.data.kind != ResultsKind::Replay {
            hints.push((&["V"], &watch_replay));
        }
        let mut controller: Vec<(&[HintAction], &str)> = vec![
            (&[HintAction::Confirm, HintAction::Start], &activate),
            (&[HintAction::More], &more),
            (&[HintAction::Back], &song_list),
        ];
        if let Some(tabs) = &tabs {
            controller.push((&[HintAction::Previous, HintAction::Next], tabs));
        }
        match self.data.kind {
            ResultsKind::Stage | ResultsKind::Summary => {}
            ResultsKind::Kept => controller.push((&[HintAction::Select], &watch_replay)),
            ResultsKind::Play => controller.push((&[HintAction::Select], &retry)),
            // The button it presses: Watch again, as R's hint says.
            ResultsKind::Replay => controller.push((&[HintAction::Select], &watch_again)),
        }
        children.push(footer(&env, screen, &hints, &controller, &note, &[], cx));
        self.finish_root(children, cx)
    }

    /// The score column at `[x, y]`, `w` wide, and its height.
    fn score_column_sized(&self, [x, y, w]: [f32; 3]) -> (Actor, f32) {
        let env = &self.env;
        let d = &self.data;
        let mut children = Vec::new();
        // The banner, with its placeholder under it.
        let bh = (w * 100.0 / 400.0).round();
        let mut ph = quad_at(
            "BannerPlaceholder",
            [w, bh],
            env.color("BannerEmpty"),
            [w / 2.0, bh / 2.0],
        );
        call(&mut ph, "cornerradius", &[6.0]);
        let mut banner = named(Kind::Sprite(Sprite::quad([w, bh])), "Banner");
        call(&mut banner, "xy", &[w / 2.0, bh / 2.0]);
        call(&mut banner, "cornerradius", &[6.0]);
        let mut holder = frame("BannerHolder", vec![banner]);
        set_image(&mut holder, "Banner", self.banner);
        children.push(ph);
        children.push(holder);
        let cut = |mut a: Actor, w: f32| {
            look::ellipsized(&mut a, w);
            a
        };
        let mut ty = bh + 16.0;
        let title = UiText::data(d.song.title.clone());
        children.push(left(
            cut(env.text("SongTitle", &title, 20.0, 700, "Text"), w),
            0.0,
            ty,
        ));
        ty += 22.0;
        let line = if d.song.artist.is_empty() {
            d.line.clone()
        } else {
            format!("{} · {}", UiText::data(&d.song.artist), d.line)
        };
        children.push(left(
            cut(env.text("SongLine", &line, 14.0, 400, "Secondary"), w),
            0.0,
            ty,
        ));
        ty += 19.0;
        if !d.mods.is_empty() {
            children.push(left(
                cut(env.text("Mods", &d.mods, 13.0, 400, "Muted"), w),
                0.0,
                ty,
            ));
            ty += 18.0;
        }
        ty += 2.0;
        // A stage the viewer watched: no play of their own to show, the
        // stage's winner in its place.
        if self.stage_watched() {
            let height = self.watched_column(ty, w, &mut children);
            let mut f = frame("ScoreColumn", children);
            call(&mut f, "xy", &[x, y]);
            return (f, height);
        }
        // Grade, score, EX.
        let mut score = env.component(
            "Results.Score",
            "Panel",
            &Spec::new([w, 66.0], ""),
            "ScoreBox",
            [0.0, ty],
        );
        // A grade of two words (DDI's "Absolute Dito", "Absolute Bot")
        // on two lines, the second under the first.
        let words = d.grade.split_once(' ');
        let first = words.map_or(d.grade.as_str(), |(first, _)| first);
        // Grades are the ruleset's words: data in every language.
        let word = |w: &str| String::from(UiText::data(w));
        set_text(&mut score, "Grade", &word(first));
        // A quit's grade is QUIT, in the danger color.
        if d.quit
            && let Some(g) = part(&mut score, "Grade")
        {
            call(g, "diffuse", &env.color("Danger"));
        }
        // One run, the percent sign in it (how wide the number is is not
        // known here).
        set_text(&mut score, "Score", &d.score);
        if let Some(p) = part(&mut score, "Percent") {
            p.visible = false;
        }
        set_text(
            &mut score,
            "Title",
            &String::from(UiText::data(format!("{} {}", d.grade, d.score))),
        );
        // A long grade ("AAAA", "★★★★") smaller, the score after it; EX
        // goes on the line under them.
        // The grade's box sized to the grade (a letter about 0.58 em in
        // the bold face), no wider than 120; the score after it, made
        // smaller if it would pass the column.
        let (full, zoom) = grade_fit(&d.grade);
        let mut second = None;
        let revealing = self.reveal.is_some();
        if let Some(g) = part(&mut score, "Grade") {
            let [gx, gy] = [g.current().pos[0], g.current().pos[1]];
            self.grade_at.set([gx, gy, ty]);
            call(g, "zoom", &[zoom]);
            if let Some((_, word)) = words {
                let line = 64.0 * zoom;
                call(g, "y", &[gy - line * 0.52]);
                let below = env.text("Grade2", &UiText::data(word), line, 700, "Gold");
                second = Some((below, ty + gy + line * 0.52));
            }
            // Being revealed: the grade is on the wheel until it lands.
            g.visible = !revealing;
        }
        if let Some((below, y)) = second {
            let mut below = left(below, 0.0, y);
            below.visible = !revealing;
            children.push(below);
        }
        // The score stays where the widest grade the wheel may show puts
        // it (the grades to the one earned and the next), so it never
        // moves as the grades roll through.
        let full = match &self.reveal {
            Some(r) => r
                .data
                .ladder
                .iter()
                .take(r.data.earned + 2)
                .map(|g| {
                    let (f, z) = grade_fit(g);
                    f * z
                })
                .fold(full * zoom, f32::max)
                / zoom,
            None => full,
        };
        let grade_w = full * zoom;
        if let Some(sc) = part(&mut score, "Score") {
            let x = sc.current().pos[0].max(grade_w + 20.0);
            call(sc, "x", &[x]);
            // The numbers face: 0.6 em a figure.
            let score_w = d.score.chars().count() as f32 * 0.6 * 56.0;
            if score_w > w - x {
                call(sc, "zoom", &[(w - x) / score_w]);
            }
        }
        if let Some(ex) = part(&mut score, "Ex") {
            ex.visible = false;
        }
        children.push(score);
        // The wheel the grade is revealed on (round AN): a window one
        // grade tall over the grade's place, up to the score; two places
        // on it, each a grade's two lines.
        if let Some(r) = &self.reveal {
            let [gx, gy, ty0] = self.grade_at.get();
            let pitch = r.timing.pitch;
            let score_x = grade_w + 20.0;
            let slots = (0..2)
                .flat_map(|i| {
                    ["A", "B"].map(|line| {
                        left(
                            env.text(&format!("Wheel{line}{i}"), "", 64.0, 700, "Gold"),
                            0.0,
                            0.0,
                        )
                    })
                })
                .collect();
            let mut wheel = frame("GradeWheel", slots);
            call(&mut wheel, "xy", &[gx, ty0 + gy]);
            wheel.clip = Some([-8.0, -pitch / 2.0, score_x - 8.0 - gx, pitch / 2.0]);
            children.push(wheel);
        }
        ty += 66.0 + 10.0;
        // The lamp, FAILED.
        let mut marks = Vec::new();
        // The game's marks, the same in every language.
        if matches!(d.kind, ResultsKind::Replay | ResultsKind::Kept) {
            marks.push((
                "Replay",
                UiText::data(super::play::REPLAY_MARK).into(),
                "Accent",
            ));
        }
        if d.failed {
            marks.push((
                "Failed",
                UiText::data(super::play::FAILED_MARK).into(),
                "Danger",
            ));
        }
        if let Some(l) = &d.lamp {
            marks.push(("Lamp", l.clone(), "Gold"));
        }
        if !marks.is_empty() || d.ex.is_some() {
            let mut mx = 0.0;
            for (name, text, color) in marks {
                let t = look::tracked(env.text(name, &text, 13.0, 700, color), 80);
                children.push(left(t, mx, ty));
                mx += look::mono_width(&text, 13.0) * 1.1 + 16.0;
            }
            if let Some(ex) = &d.ex {
                children.push(right(env.numbers("Ex", ex, 14.0, "Muted"), w, ty));
            }
            ty += 22.0;
        }
        // What the next letter up would have taken (DDI's): one quiet
        // line.
        if let Some(next) = &d.next_grade {
            children.push(left(
                cut(env.text("NextGrade", next, 13.0, 400, "Muted"), w),
                0.0,
                ty,
            ));
            ty += 20.0;
        }
        // Judgements.
        let max = d
            .judgements
            .iter()
            .map(|j| j.count)
            .max()
            .unwrap_or(1)
            .max(1) as f32;
        let row_h = if d.judgements.len() > 6 { 22.0 } else { 26.0 };
        // DDI's rows name both words of a tier and count each side: the
        // bars start after the longest name and are shorter.
        let sided = d.judgements.iter().any(|j| j.sides.is_some());
        for (i, j) in d.judgements.iter().enumerate() {
            let mut row = env.component(
                "Results.Judgement",
                "List.Row",
                &Spec::new([w, row_h], &j.name),
                &format!("Judgement{i}"),
                [0.0, ty],
            );
            set_text(&mut row, "Name", &j.name);
            set_text(&mut row, "Title", &j.name);
            let count = match j.sides {
                Some([early, late]) => format!("{early} / {late}"),
                None => j.count.to_string(),
            };
            set_text(&mut row, "Count", &count);
            set_text(&mut row, "Subtitle", &count);
            crate::widgets::play(&mut row, &j.color);
            if let Some(b) = part(&mut row, "Bar") {
                let share = j.count as f32 / max;
                if sided {
                    let x = b.current().pos[0];
                    call(b, "x", &[x + 44.0]);
                    call(b, "zoomx", &[share * 0.55]);
                } else {
                    call(b, "zoomx", &[share]);
                }
                b.visible = j.count > 0;
            }
            row.finish_tweening();
            children.push(row);
            ty += row_h;
        }
        ty += 8.0;
        // The stats, two columns.
        children.push(quad_at(
            "StatsLine",
            [w, 1.0],
            env.color("Line"),
            [w / 2.0, ty],
        ));
        ty += 14.0;
        // Two a row; one with a long value takes a row of its own.
        let (mut col, mut yy) = (0, ty);
        for (i, (label, value)) in d.stats.iter().enumerate() {
            let wide = value.chars().count() > 9;
            if wide && col == 1 {
                col = 0;
                yy += 20.0;
            }
            let (x0, cw) = if wide {
                (0.0, w)
            } else {
                (col as f32 * (w / 2.0 + 8.0), w / 2.0 - 8.0)
            };
            children.push(left(
                cut(
                    env.text(&format!("Stat{i}"), label, 13.0, 400, "Muted"),
                    if wide { w * 0.45 } else { cw - 70.0 },
                ),
                x0,
                yy,
            ));
            children.push(right(
                env.numbers(&format!("StatValue{i}"), value, 13.0, "Text"),
                x0 + cw,
                yy,
            ));
            if wide || col == 1 {
                col = 0;
                yy += 20.0;
            } else {
                col = 1;
            }
        }
        let height = if col == 1 { yy + 20.0 } else { yy };
        let mut f = frame("ScoreColumn", children);
        call(&mut f, "xy", &[x, y]);
        (f, height)
    }

    /// A panel with its title and note.
    fn panel(
        &self,
        name: &str,
        title: &str,
        note: &str,
        rect: [f32; 4],
        content: Vec<Actor>,
    ) -> Actor {
        let [x, y, w, h] = rect;
        let mut p = self.env.component(
            "Panel",
            "Panel",
            &Spec::new([w, h], title),
            &format!("Panel.{name}"),
            [x, y],
        );
        set_text(&mut p, "Note", note);
        if let Kind::Frame(c) = &mut p.kind {
            c.extend(content);
        }
        p
    }

    /// The chosen set's panels: two side by side a row, the last of an
    /// odd count across.
    fn panels_actor(&self, rect: [f32; 4]) -> Actor {
        if self.stage.is_some() {
            return self.stage_panels(rect);
        }
        if self.data.kind == ResultsKind::Summary {
            return frame("Panels", self.summary_lines(rect));
        }
        frame("Panels", self.graph_panels(rect))
    }

    /// A summary's notes in the graphs' place (round DW): why only what
    /// was kept shows, and when it was played, quiet lines from its top.
    fn summary_lines(&self, [x, y, w, _]: [f32; 4]) -> Vec<Actor> {
        self.data
            .notes
            .iter()
            .flat_map(|n| super::dialog::wrap_lines(n, w, 14.0))
            .enumerate()
            .map(|(i, line)| {
                left(
                    self.env.text(&format!("Note{i}"), &line, 14.0, 400, "Muted"),
                    x,
                    y + 12.0 + i as f32 * 20.0,
                )
            })
            .collect()
    }

    /// The chosen set's panels in `rect`.
    fn graph_panels(&self, [x, y, w, h]: [f32; 4]) -> Vec<Actor> {
        let gap = 16.0;
        let kinds = self.data.panels();
        let mut children = Vec::new();
        let n = kinds.len();
        let rects: Vec<[f32; 4]> = match n {
            0 => Vec::new(),
            1 => vec![[x, y, w, h]],
            2 => {
                let top = (h - gap) * 0.62;
                vec![[x, y, w, top], [x, y + top + gap, w, h - top - gap]]
            }
            _ => {
                let rows = n.div_ceil(2);
                let (pw, ph) = ((w - gap) / 2.0, (h - gap * (rows - 1) as f32) / rows as f32);
                (0..n)
                    .map(|i| {
                        let (c, r) = ((i % 2) as f32, (i / 2) as f32);
                        let wide = i == n - 1 && n % 2 == 1;
                        [
                            x + c * (pw + gap),
                            y + r * (ph + gap),
                            if wide { w } else { pw },
                            ph,
                        ]
                    })
                    .collect()
            }
        };
        for (kind, rect) in kinds.iter().copied().zip(rects) {
            children.push(self.panel_of(kind, rect));
        }
        children
    }

    /// A panel of `kind` in `rect`.
    fn panel_of(&self, kind: PanelKind, rect: [f32; 4]) -> Actor {
        match kind {
            PanelKind::Timing => self.timing_panel(rect, rect[2] > 600.0),
            PanelKind::Life => self.life_panel(rect),
            PanelKind::Offsets => self.offsets_panel(rect),
            PanelKind::Lanes => self.lanes_panel(rect),
            PanelKind::Beats => self.beats_panel(rect),
        }
    }

    /// How far either way the timing panels reach (ms): the hits' spread,
    /// at least twice the best window, at most the widest.
    fn range(&self) -> f32 {
        let widest = self
            .data
            .windows
            .iter()
            .map(|w| w.early.max(w.late))
            .fold(0.0f32, f32::max);
        let best = self
            .data
            .windows
            .first()
            .map_or(22.0, |w| w.early.max(w.late));
        let mut spread: Vec<f32> = self
            .data
            .hits
            .iter()
            .filter_map(|h| h.offset.map(f32::abs))
            .collect();
        spread.sort_by(f32::total_cmp);
        let p98 = spread
            .get(spread.len().saturating_sub(1) * 98 / 100)
            .copied()
            .unwrap_or(0.0);
        let r = p98.max(best * 2.0);
        let r = if widest > 0.0 { r.min(widest) } else { r };
        (r / 5.0).ceil().max(2.0) * 5.0
    }

    /// The timing histogram, bins colored by the ruleset's windows, the
    /// best window's band behind them.
    fn timing_panel(&self, rect: [f32; 4], large: bool) -> Actor {
        let env = &self.env;
        let [_, _, w, h] = rect;
        let (mean, sd) = self.data.timing();
        let note = rm::timing_note(signed(mean, 1), format!("{sd:.1}"));
        let inner = [14.0, 40.0, w - 28.0, h - 40.0 - 30.0];
        let range = self.range();
        // An odd count: a bin centred on 0, so a perfect play's bar
        // stands on the axis.
        let bins = if large { 61 } else { 31 };
        let bin = 2.0 * range / bins as f32;
        let offsets: Vec<f32> = self.data.hits.iter().filter_map(|h| h.offset).collect();
        let counts = graph::histogram(&offsets, [-range, range], bins);
        let max = counts.iter().copied().max().unwrap_or(1).max(1) as f32;
        let [ix, iy, iw, ih] = inner;
        let mut c = Vec::new();
        let px = |ms: f32| ix + iw * ((ms + range) / (2.0 * range)).clamp(0.0, 1.0);
        // The best window's band.
        if let Some(win) = self.data.windows.first() {
            let (a, b) = (px(-win.early), px(win.late));
            c.push(quad_at(
                "Window",
                [b - a, ih],
                env.color("Window"),
                [(a + b) / 2.0, iy + ih / 2.0],
            ));
        }
        // The zero line behind the bars, so a bar on it is not cut.
        c.push(graph::segment(
            [px(0.0), iy],
            [px(0.0), iy + ih],
            1.0,
            env.color("Graph.Axis"),
        ));
        let slot = iw / bins as f32;
        for (i, &n) in counts.iter().enumerate() {
            if n == 0 {
                continue;
            }
            let centre = -range + bin * (i as f32 + 0.5);
            let color = self
                .data
                .windows
                .iter()
                .find(|w| {
                    if centre < 0.0 {
                        -centre <= w.early
                    } else {
                        centre <= w.late
                    }
                })
                .map_or(self.data.miss_color(), |w| w.color.as_str());
            let bh = n as f32 / max * ih;
            let mut q = quad("", [(slot - 1.0).max(1.0), bh], env.color(color));
            call(
                &mut q,
                "xy",
                &[ix + slot * (i as f32 + 0.5), iy + ih - bh / 2.0],
            );
            c.push(q);
        }
        c.push(left(
            env.text(
                "Early",
                &rm::timing_early(format!("{range:.0}")),
                12.0,
                400,
                "Faint",
            ),
            ix,
            iy + ih + 14.0,
        ));
        c.push(right(
            env.text(
                "Late",
                &rm::timing_late(format!("{range:.0}")),
                12.0,
                400,
                "Faint",
            ),
            ix + iw,
            iy + ih + 14.0,
        ));
        self.panel("Timing", &rm::panel_timing(), &note, rect, c)
    }

    /// The song's length, at least the last thing that happened.
    fn length(&self) -> f32 {
        let last_hit = self.data.hits.last().map_or(0.0, |h| h.time);
        let last_life = self.data.life.last().map_or(0.0, |l| l.0);
        self.data.song.length.max(last_hit).max(last_life).max(1.0)
    }

    fn life_panel(&self, rect: [f32; 4]) -> Actor {
        let env = &self.env;
        let [_, _, w, h] = rect;
        // The largest fall in a few seconds: a bad burst, even where life
        // came back after it (a lowest would mostly say where it began).
        let drop = self
            .data
            .steepest_drop(DROP_WINDOW)
            .filter(|&(d, _, _)| d >= 0.005);
        let note = match drop {
            Some((d, from, _)) => {
                rm::life_drop(format!("{:.0}", d * 100.0), super::data::clock(from))
            }
            None => rm::life_no_drop(),
        };
        let len = self.length();
        let inner = [14.0, 40.0, w - 28.0, h - 40.0 - 30.0];
        let [ix, iy, iw, ih] = inner;
        // Where it fell, faintly behind the line.
        let mut band = Vec::new();
        if let Some((_, from, to)) = drop {
            let px = |t: f32| ix + iw * (t / len).clamp(0.0, 1.0);
            let (a, b) = (px(from), px(to).max(px(from) + 2.0));
            band.push(quad_at(
                "Life.Drop",
                [b - a, ih],
                with_alpha(env.color("Danger"), 0.18),
                [(a + b) / 2.0, iy + ih / 2.0],
            ));
        }
        // As steps: life holds until it changes, to where the play ended.
        let steps = self.data.life_line(len);
        let mut c = band;
        if !steps.is_empty() {
            c.push(graph::line_graph(
                "Life.Graph",
                &*env.look,
                &steps,
                [0.0, len],
                [0.0, 1.0],
                inner,
            ));
        }
        // The gauge's danger line, dashed.
        if let Some(d) = self.data.danger.filter(|d| *d > 0.0 && *d < 1.0) {
            let dy = iy + ih * (1.0 - d);
            let mut x = ix;
            while x < ix + iw {
                c.push(graph::segment(
                    [x, dy],
                    [(x + 6.0).min(ix + iw), dy],
                    1.0,
                    env.color("Danger"),
                ));
                x += 10.0;
            }
        }
        c.push(left(
            env.numbers("LifeStart", "0:00", 12.0, "Faint"),
            ix,
            iy + ih + 14.0,
        ));
        c.push(right(
            env.numbers("LifeEnd", &super::data::clock(len), 12.0, "Faint"),
            ix + iw,
            iy + ih + 14.0,
        ));
        self.panel("Life", &rm::panel_life(), &note, rect, c)
    }

    /// Each hit's offset over the song (early above), misses as lines,
    /// each point in its note's By beat row's color
    /// ([`ResultsScreen::beat_rows`]): the commonest row's drawn first,
    /// the rarer over it; a hit whose place was not kept (a play kept
    /// before it was) in `Graph.Point`. One frame of points a color.
    fn offsets_panel(&self, rect: [f32; 4]) -> Actor {
        let env = &self.env;
        let [_, _, w, h] = rect;
        let len = self.length();
        let [ix, iy, iw, ih] = [14.0, 40.0, w - 28.0, h - 40.0 - 14.0];
        let range = self.range();
        let mut c = vec![graph::segment(
            [ix, iy + ih / 2.0],
            [ix + iw, iy + ih / 2.0],
            1.0,
            env.color("Graph.Axis"),
        )];
        let rows = self.beat_rows(h);
        let mut by_row: Vec<Vec<[f32; 2]>> = vec![Vec::new(); rows.len()];
        let mut unplaced = Vec::new();
        let mut misses = 0;
        for hit in &self.data.hits {
            let x = ix + (hit.time / len).clamp(0.0, 1.0) * iw;
            match hit.offset {
                Some(o) => {
                    let at = [x, iy + ih / 2.0 + (o / range).clamp(-1.0, 1.0) * ih / 2.0];
                    let row = hit
                        .beat
                        .and_then(|b| rows.iter().position(|g| g.places.contains(&b)));
                    match row {
                        Some(i) => by_row[i].push(at),
                        None => unplaced.push(at),
                    }
                }
                None => {
                    misses += 1;
                    c.push(graph::segment(
                        [x, iy],
                        [x, iy + ih],
                        1.5,
                        env.color(self.data.miss_color()),
                    ));
                }
            }
        }
        if !unplaced.is_empty() {
            c.push(graph::points(
                "Offsets.Points",
                &unplaced,
                2.0,
                env.color("Graph.Point"),
            ));
        }
        let mut order: Vec<usize> = (0..rows.len()).filter(|&i| !by_row[i].is_empty()).collect();
        order.sort_by_key(|&i| (std::cmp::Reverse(by_row[i].len()), i));
        for i in order {
            c.push(graph::points(
                &format!("Offsets.Points{i}"),
                &by_row[i],
                2.0,
                self.row_color(&rows[i]),
            ));
        }
        let note = match misses {
            0 => rm::offsets_range(format!("{range:.0}")),
            n => rm::offsets_misses(n),
        };
        self.panel("Offsets", &rm::panel_offsets(), &note, rect, c)
    }

    /// The By beat panel's rows in a panel `h` tall
    /// ([`ResultsData::beat_groups`]: as many as fit, the rare places
    /// together). The offsets panel colors its points by them, asked at
    /// its own height: the two panels are the same height in every panel
    /// set that has them (in one row, or one under another on a phone),
    /// so the points and the rows never disagree.
    fn beat_rows(&self, h: f32) -> Vec<BeatGroup> {
        let ih = h - 40.0 - 12.0;
        let rows = ((ih / BEAT_ROW).floor() as usize).clamp(1, 7);
        let known = self.data.hits.iter().filter(|h| h.beat.is_some()).count() as u32;
        self.data.beat_groups(rows, (known / 50).max(5))
    }

    /// A By beat row's color, and its points': its place's
    /// ([`look::quant_color`]), or for Other's several one no place has
    /// ([`look::beat_other_color`], review 7).
    fn row_color(&self, g: &BeatGroup) -> Rgba {
        let place = match g.places.as_slice() {
            [one] => *one,
            _ => return look::beat_other_color(&*self.env.look),
        };
        look::quant_color(&*self.env.look, place)
    }

    /// Per lane, the hits short of the best tier.
    fn lanes_panel(&self, rect: [f32; 4]) -> Actor {
        let env = &self.env;
        let [_, _, w, h] = rect;
        let best = self.data.windows.first();
        let lanes = self.data.lanes.len().max(1);
        let mut counts = vec![0u32; lanes];
        let mut sums = vec![0f32; lanes];
        for hit in &self.data.hits {
            let l = usize::from(hit.lane).min(lanes - 1);
            match hit.offset {
                Some(o) if best.is_none_or(|b| o < -b.early || o > b.late) => {
                    counts[l] += 1;
                    sums[l] += o;
                }
                None => counts[l] += 1,
                _ => {}
            }
        }
        let max = counts.iter().copied().max().unwrap_or(1).max(1) as f32;
        let [ix, iy, iw, ih] = [14.0, 40.0, w - 28.0, h - 40.0 - 44.0];
        let slot = iw / lanes as f32;
        // Room for a name and a mean under each lane, else the symbol and
        // the count.
        let roomy = slot >= 84.0;
        let mut c = Vec::new();
        for l in 0..lanes {
            let bh = counts[l] as f32 / max * ih;
            let cxl = ix + slot * (l as f32 + 0.5);
            if counts[l] > 0 {
                let mut q = quad_at(
                    "",
                    [slot * 0.5, bh],
                    env.color("Graph.Bar"),
                    [cxl, iy + ih - bh / 2.0],
                );
                call(&mut q, "cornerradius", &[2.0]);
                c.push(q);
            }
            let lane = self.data.lanes.get(l).cloned().unwrap_or_default();
            let name = if roomy {
                format!("{} {}", lane.symbol, lane.label)
            } else {
                lane.symbol.clone()
            };
            let mut t = env.text(&format!("Lane{l}"), &name, 13.0, 600, "Secondary");
            look::ellipsized(&mut t, slot - 4.0);
            call(&mut t, "xy", &[cxl, iy + ih + 14.0]);
            c.push(t);
            let note = if roomy {
                let mean = if counts[l] > 0 {
                    sums[l] / counts[l] as f32
                } else {
                    0.0
                };
                format!("{} · {} ms", counts[l], signed(mean, 0))
            } else {
                counts[l].to_string()
            };
            let mut n = env.numbers(&format!("LaneNote{l}"), &note, 12.0, "Muted");
            call(&mut n, "xy", &[cxl, iy + ih + 32.0]);
            c.push(n);
        }
        let title = match self.data.judgements.first() {
            Some(j) => rm::panel_lanes(j.name.as_str()),
            None => rm::panel_lanes_any(),
        };
        self.panel("Lanes", &title, "", rect, c)
    }

    /// The hits by their notes' places in the beat: a row each (the rare
    /// ones together), its count, its mean and spread on the timing
    /// panels' scale, the best window behind them, and the numbers.
    fn beats_panel(&self, rect: [f32; 4]) -> Actor {
        let env = &self.env;
        let [_, _, w, h] = rect;
        let [ix, iy, iw, ih] = [14.0, 40.0, w - 28.0, h - 40.0 - 12.0];
        let row = BEAT_ROW;
        let groups = self.beat_rows(h);
        let mut c = Vec::new();
        if groups.is_empty() {
            let why = if self.data.hits.is_empty() {
                rm::beats_none()
            } else {
                rm::beats_not_kept()
            };
            let mut t = env.text("Beats.Empty", &why, 13.0, 400, "Muted");
            look::ellipsized(&mut t, iw);
            c.push(left(t, ix, iy + ih / 2.0));
            return self.panel("Beats", &rm::panel_beats(), "", rect, c);
        }
        let range = self.range();
        let (track_x, track_w) = (ix + 104.0, (iw - 104.0 - 104.0).max(40.0));
        let px = |ms: f32| track_x + track_w * ((ms + range) / (2.0 * range)).clamp(0.0, 1.0);
        // The rows centered in the room, the best window's band and the
        // zero line behind them all.
        let top = iy + (ih - row * groups.len() as f32) / 2.0;
        let span = row * groups.len() as f32;
        if let Some(win) = self.data.windows.first() {
            let (a, b) = (px(-win.early), px(win.late));
            c.push(quad_at(
                "Window",
                [b - a, span],
                env.color("Window"),
                [(a + b) / 2.0, top + span / 2.0],
            ));
        }
        c.push(graph::segment(
            [px(0.0), top],
            [px(0.0), top + span],
            1.0,
            env.color("Graph.Axis"),
        ));
        for (i, g) in groups.iter().enumerate() {
            let y = top + row * (i as f32 + 0.5);
            // The row's color, as its points have it in the offsets
            // panel: a mark before its name, and its spread and mean.
            let color = self.row_color(g);
            let mut mark = quad_at(&format!("BeatMark{i}"), [8.0, 8.0], color, [ix + 4.0, y]);
            call(&mut mark, "cornerradius", &[4.0]);
            c.push(mark);
            c.push(left(
                env.text(&format!("Beat{i}"), &g.name, 13.0, 600, "Secondary"),
                ix + 14.0,
                y,
            ));
            c.push(right(
                env.numbers(
                    &format!("BeatCount{i}"),
                    &g.count.to_string(),
                    12.0,
                    "Muted",
                ),
                track_x - 12.0,
                y,
            ));
            if g.count > g.misses {
                // The spread (a standard deviation either way), the mean
                // across it.
                let (a, b) = (
                    px(g.mean - g.sd),
                    px(g.mean + g.sd).max(px(g.mean - g.sd) + 2.0),
                );
                let mut spread = quad_at(
                    "",
                    [b - a, 6.0],
                    with_alpha(color, 0.45),
                    [(a + b) / 2.0, y],
                );
                call(&mut spread, "cornerradius", &[3.0]);
                c.push(spread);
                c.push(quad_at("", [2.0, 14.0], color, [px(g.mean), y]));
            }
            // A readout, the same in every language.
            let stats = if g.count > g.misses {
                UiText::data(format!("{} · σ {:.1}", signed(g.mean, 1), g.sd)).into()
            } else {
                "—".to_string()
            };
            c.push(right(
                env.numbers(&format!("BeatStats{i}"), &stats, 12.0, "Muted"),
                ix + iw,
                y,
            ));
        }
        self.panel("Beats", &rm::panel_beats(), &rm::beats_note(), rect, c)
    }

    fn bottom_bar(&self, [x, y, w, h]: [f32; 4]) -> Actor {
        let env = &self.env;
        // Upright on a phone: the editor on a row of its own (two where
        // it needs them, [`EditorFit::second_row`]), the buttons under it.
        let two_rows = self.upright();
        let (mid, edit_mid) = if two_rows {
            let base = h - self.editor_extra();
            (base * 0.75 + (h - base), base * 0.27)
        } else {
            (h / 2.0, h / 2.0)
        };
        let mut c = Vec::new();
        // Right to left: the main button, then the others.
        let mut right_edge = w;
        for (name, label, kind) in self.bar_buttons().into_iter().rev() {
            let bw = (look::mono_width(&label, 15.0) + 40.0).max(112.0);
            c.push(env.component(
                kind,
                "Button",
                &Spec::new([bw, 48.0], label.as_str()),
                name,
                [right_edge - bw / 2.0, mid],
            ));
            right_edge -= bw + 12.0;
        }
        if let Some(o) = &self.data.offset {
            // Beside the buttons, up to the bar's gap before the first;
            // on a row of its own, the bar's width.
            let fit = self.editor_fit(o, if two_rows { w } else { right_edge });
            let label = if fit.short {
                rm::offset()
            } else {
                rm::song_offset()
            };
            c.push(left(
                env.text("OffsetLabel", &label, 15.0, 600, "Secondary"),
                0.0,
                edit_mid,
            ));
            let bx = fit.controls;
            let value = rm::offset_value(signed((o.current * 1000.0) as f32, 0));
            let room = value_room(&value);
            c.push(env.component(
                "Button",
                "Button",
                &Spec::new([44.0, 44.0], "−1"),
                "OffsetDown",
                [bx + 22.0, edit_mid],
            ));
            let mut v = env.numbers("OffsetValue", &value, 20.0, "Text");
            call(&mut v, "xy", &[bx + 44.0 + room / 2.0, edit_mid]);
            c.push(v);
            c.push(env.component(
                "Button",
                "Button",
                &Spec::new([44.0, 44.0], "+1"),
                "OffsetUp",
                [bx + 44.0 + room + 22.0, edit_mid],
            ));
            // The buttons after them: on the same row, or from the left
            // edge of a row of their own.
            let (mut bx, row) = if fit.second_row {
                (0.0, edit_mid + EDITOR_ROW)
            } else {
                (bx + 44.0 + room + 44.0 + EDITOR_GAP, edit_mid)
            };
            // This play's mean as an offset, while it is not the offset
            // set (as the old results offered it).
            if let Some(label) = fit.mean.then(|| mean_label(o)).flatten() {
                let uw = look::mono_width(&label, 15.0) + 28.0;
                c.push(env.component(
                    "Button",
                    "Button",
                    &Spec::new([uw, 44.0], label.as_str()),
                    "UseMean",
                    [bx + uw / 2.0, row],
                ));
                bx += uw + EDITOR_GAP;
            }
            if fit.reset {
                let reset = ddi_l10n::msg::common::reset();
                let rw = look::mono_width(&reset, 15.0) + 28.0;
                c.push(env.component(
                    "Button",
                    "Button",
                    &Spec::new([rw, 44.0], reset.as_str()),
                    "ResetOffset",
                    [bx + rw / 2.0, row],
                ));
            }
        }
        let mut f = frame("Bottom", c);
        call(&mut f, "xy", &[x, y]);
        f
    }

    /// Upright on a phone: the bar's buttons on a row of their own, the
    /// editor on a row (or two) above them.
    fn upright(&self) -> bool {
        self.compact && self.screen[0] < self.screen[1]
    }

    /// What the song timing editor shows and where, in `room` (its row's
    /// width beside the bar's buttons, or the bar's on a row of its own),
    /// from its words' widths. Each step only where the one before does
    /// not fit: the label in full (a wide screen's), then its short form
    /// (a phone's), then −1 just the bar's gap after the label's words
    /// rather than where the design puts it; upright on a phone, a
    /// second row for Match this play
    /// and Reset (the bar a row taller); then Reset leaves the bar, then
    /// Match this play (both stay in More, which has every one of the
    /// editor's actions). Its −1 and +1 and the label always show.
    fn editor_fit(&self, o: &SongOffset, room: f32) -> EditorFit {
        let value = rm::offset_value(signed((o.current * 1000.0) as f32, 0));
        let controls = 44.0 + value_room(&value) + 44.0;
        let mean_w = mean_label(o).map(|l| look::mono_width(&l, 15.0) + 28.0);
        let reset_w = (o.current != 0.0)
            .then(|| look::mono_width(&ddi_l10n::msg::common::reset(), 15.0) + 28.0);
        // The label's forms, each first where the design puts −1 after
        // it, then just the bar's gap after its words.
        let labels: &[(bool, bool)] = if self.compact {
            &[(true, false), (true, true)]
        } else {
            &[(false, false), (true, false), (true, true)]
        };
        let at = |short: bool, tight: bool| {
            let (label, design) = if short {
                (rm::offset(), 64.0)
            } else {
                (rm::song_offset(), 118.0)
            };
            let words = look::mono_width(&label, 15.0) + EDITOR_GAP;
            if tight { words } else { words.max(design) }
        };
        let after = |mean: bool, reset: bool| {
            [
                mean.then_some(mean_w).flatten(),
                reset.then_some(reset_w).flatten(),
            ]
            .into_iter()
            .flatten()
            .map(|w| w + EDITOR_GAP)
            .sum::<f32>()
        };
        let (mean, reset) = (mean_w.is_some(), reset_w.is_some());
        for (mean, reset) in [(mean, reset), (mean, false), (false, false)] {
            for &(short, tight) in labels {
                let x = at(short, tight);
                if x + controls + after(mean, reset) <= room + 0.01 {
                    return EditorFit::row(x, short, mean, reset);
                }
            }
            if self.upright()
                && at(true, false) + controls <= room + 0.01
                && after(mean, reset) <= room + EDITOR_GAP + 0.01
            {
                let mut fit = EditorFit::row(at(true, false), true, mean, reset);
                fit.second_row = mean || reset;
                return fit;
            }
        }
        EditorFit::row(at(true, true), true, false, false)
    }

    /// How much taller the bar is for the editor's second row.
    fn editor_extra(&self) -> f32 {
        let second = self.upright()
            && self.data.offset.is_some_and(|o| {
                let (_, _, m) = self.compact_bars_base();
                self.editor_fit(&o, self.screen[0] - 2.0 * m).second_row
            });
        if second { EDITOR_ROW } else { 0.0 }
    }

    /// A play's "Watch replay" goes in the bar only on an upright phone
    /// (its own row): elsewhere the offset editor needs the bar's room,
    /// and it goes on top, by the title ([`Self::top_replay`]).
    fn replay_in_bar(&self) -> bool {
        self.data.kind != ResultsKind::Play || (self.compact && self.screen[0] < self.screen[1])
    }

    /// A play's "Watch replay" on top, where the bar has no room for it.
    fn top_replay(&self, at: [f32; 2]) -> Option<Actor> {
        if self.replay_in_bar() || self.actions.replay.is_none() {
            return None;
        }
        let label = rm::watch_replay();
        let bw = look::mono_width(&label, 15.0) + 40.0;
        Some(self.env.component(
            "Button",
            "Button",
            &Spec::new([bw, 40.0], label.as_str()),
            "WatchReplay",
            [at[0] + bw / 2.0, at[1]],
        ))
    }

    /// The bar's buttons, left to right: name, label, component. Again
    /// (`Retry`) first, Next or Back (`SongList`) last, all plain buttons
    /// (the accent's look read as a focus beside the focus outline on
    /// the last).
    fn bar_buttons(&self) -> Vec<(&'static str, UiText, &'static str)> {
        let mut v = Vec::new();
        let replay = self.actions.replay.is_some();
        match self.data.kind {
            ResultsKind::Play => {
                v.push(("Retry", rm::again(), "Button"));
                if replay && self.replay_in_bar() {
                    v.push(("WatchReplay", rm::watch_replay(), "Button"));
                }
            }
            ResultsKind::Replay => v.push(("Retry", rm::watch_again(), "Button")),
            ResultsKind::Kept => {
                if replay {
                    v.push(("WatchReplay", rm::watch_replay(), "Button"));
                }
            }
            ResultsKind::Stage | ResultsKind::Summary => {}
        }
        v.push(("SongList", self.song_list_label(), "Button"));
        v
    }

    /// The last button's label (`SongList`), what happens next: "Next"
    /// after a play just finished, "Back to room" after a stage, "Back"
    /// where the results were opened from elsewhere (round RB).
    fn song_list_label(&self) -> UiText {
        match self.data.kind {
            ResultsKind::Play => rm::next(),
            ResultsKind::Stage => ddi_l10n::msg::room::results_back(),
            ResultsKind::Kept | ResultsKind::Replay | ResultsKind::Summary => rm::back(),
        }
    }

    /// Left and Right: the focus along the bar's buttons (from anywhere
    /// else, to its first or last).
    fn bar_focus(&self, action: MenuAction, root: &Actor, cx: &mut Cx) {
        let names: Vec<&str> = self
            .bar_buttons()
            .into_iter()
            .map(|(n, _, _)| n)
            .filter(|n| hit::find(root, n).is_some())
            .collect();
        if names.is_empty() {
            return;
        }
        let left = matches!(action, MenuAction::Left | MenuAction::Previous);
        let next = match names.iter().position(|n| Some(*n) == cx.focused()) {
            Some(i) if left => i.saturating_sub(1),
            Some(i) => (i + 1).min(names.len() - 1),
            None if left => names.len() - 1,
            None => 0,
        };
        cx.focus(names[next]);
    }

    /// A new song offset (seconds): kept by the shell, the bar drawn
    /// again (its buttons depend on it).
    fn set_offset(&mut self, seconds: f64, root: &mut Actor, cx: &mut Cx) {
        let Some(o) = &mut self.data.offset else {
            return;
        };
        let seconds = ((seconds * 1000.0).round() / 1000.0).clamp(-1.0, 1.0);
        o.current = seconds;
        if let Some(f) = &self.actions.offset {
            f(seconds);
        }
        // The editor's second row come or gone: the bar's height and the
        // content's view change with it, the whole layout built again.
        let extra = self.editor_extra();
        if self.compact && extra != self.built_extra {
            let left = root.tween_time_left();
            *root = self.make_root(cx);
            super::relaid(root, left, cx);
            self.scroll = self.scroll.min(self.max_scroll());
            self.scroll_by(0.0, root);
        } else {
            let fresh = if self.compact {
                let (_, bottom, m) = self.compact_bars();
                let [w, h] = self.screen;
                self.bottom_bar([m, h - bottom, w - 2.0 * m, bottom])
            } else {
                let (_, panels, bar_y) = self.places();
                self.bottom_bar([panels[0], bar_y, panels[2], 76.0])
            };
            if let Some(b) = hit::find_mut(root, "Bottom") {
                super::refill(b, fresh);
            }
        }
        // Focus stays where it was, or on Again when its button went.
        if let Some(f) = cx.focused()
            && hit::find(root, f).is_none()
        {
            cx.focus("Retry");
        }
        self.publish();
    }

    fn publish(&self) {
        let mut st = self.env.state.borrow_mut();
        st.screen = "results".into();
        st.compact = self.compact;
        st.scroll = self.scroll;
        st.panels = self
            .data
            .panel_sets
            .get(self.data.panel_set)
            .map(|s| s.name.clone())
            .unwrap_or_default();
        st.song_offset = self
            .data
            .offset
            .map_or(0, |o| (o.current * 1000.0).round() as i32);
        st.song = self.data.song.title.clone();
        st.backdrop = self.backdrop.source().map(str::to_string);
        drop(st);
        self.stage_publish();
    }

    fn retry(&mut self, cx: &mut Cx) {
        // A kept play has no Again: Start or Select there is its replay.
        if self.data.kind == ResultsKind::Kept {
            return self.watch_replay(cx);
        }
        // A stage is played once; a summary has nothing to play.
        if matches!(self.data.kind, ResultsKind::Stage | ResultsKind::Summary) {
            return;
        }
        self.env.state.borrow_mut().status = "retry".into();
        if let Some(r) = self.actions.retry.clone() {
            let env = self.env.clone();
            r(&env, cx);
        }
    }

    fn watch_replay(&mut self, cx: &mut Cx) {
        if let Some(r) = self.actions.replay.clone() {
            self.env.state.borrow_mut().status = "watch replay".into();
            let env = self.env.clone();
            r(&env, cx);
        }
    }

    fn open_more(&self, cx: &mut Cx) {
        let mut items: Vec<_> = self
            .bar_buttons()
            .into_iter()
            .map(|(id, label, _)| (id.into(), label.into()))
            .collect();
        if !self.replay_in_bar() && self.actions.replay.is_some() {
            items.push(("WatchReplay".into(), rm::watch_replay().into()));
        }
        if let Some(offset) = self.data.offset {
            items.extend([
                ("OffsetDown".into(), rm::more_offset_down().into()),
                ("OffsetUp".into(), rm::more_offset_up().into()),
                ("ResetOffset".into(), rm::more_reset_offset().into()),
            ]);
            if offset.suggested.is_some() {
                items.push(("UseMean".into(), rm::more_use_mean().into()));
            }
        }
        super::action_menu(&self.env, &rm::more_title(), items, "Results.More", cx);
    }

    fn controller_focus(&mut self, action: MenuAction, root: &mut Actor, cx: &mut Cx) {
        let controls: Vec<_> = self
            .focusables()
            .into_iter()
            .filter(|f| hit::find(root, &f.name).is_some_and(|p| hit::shown(root, &p)))
            .collect();
        if controls.is_empty() {
            return;
        }
        let at = controls
            .iter()
            .position(|f| Some(f.name.as_str()) == cx.focused())
            .unwrap_or(0);
        if action == MenuAction::Up && at == 0 {
            cx.enter_chrome();
            return;
        }
        let next = if matches!(action, MenuAction::Up | MenuAction::Left) {
            at.saturating_sub(1)
        } else {
            (at + 1).min(controls.len() - 1)
        };
        let name = &controls[next].name;
        if self.compact
            && let Some(path) = hit::find(root, name)
            && hit::target_of(root, &path).is_some_and(|t| t.within("ResultsClip"))
            && let Some(rect) = hit::bounds(root, &hit::IDENTITY, &path)
        {
            let (top, bottom, _) = self.compact_bars();
            let y0 = rect[1] / self.zoom;
            let y1 = rect[3] / self.zoom;
            let delta = if y0 < top {
                y0 - top
            } else {
                (y1 - (self.screen[1] - bottom)).max(0.0)
            };
            self.scroll_by(delta, root);
        }
        cx.focus(name.clone());
    }

    pub(super) fn song_list(&mut self, cx: &mut Cx) {
        self.env.state.borrow_mut().status = "song list".into();
        match self.actions.song_list.clone() {
            Some(f) => {
                let env = self.env.clone();
                f(&env, cx);
            }
            None => super::leave(&self.env, cx, true),
        }
    }
}

/// "−2.1", "+3": a signed number with a real minus sign. (An `f32`
/// widens exactly, and its digits are those of its exact value: the text
/// is the same as of the `f32` itself.)
pub fn signed(v: impl Into<f64>, decimals: usize) -> String {
    let v: f64 = v.into();
    let s = format!("{:.*}", decimals, v.abs());
    let zero = s.chars().all(|c| c == '0' || c == '.');
    if zero {
        s
    } else if v < 0.0 {
        format!("−{s}")
    } else {
        format!("+{s}")
    }
}

/// The grade revealed on the screen (round AN, `results_reveal.rs`): each
/// frame's grade, sign and numbers put on the tree as built; at the end
/// the tree as built again and the shell told.
impl ResultsScreen {
    /// The reveal at the screen's age on `root`; done, or none to reveal,
    /// the shell told the grade landed.
    fn reveal_step(&mut self, root: &mut Actor, cx: &mut Cx) {
        let Some(r) = &self.reveal else {
            // Nothing revealed (or its end told already, or waiting for
            // its beat): the line now, or when the beat is over.
            if self.say_at.is_none_or(|at| self.age >= at) {
                self.tell_landed(cx, Landed::Revealed);
            }
            return;
        };
        let beat = r.timing.say_after as f32;
        if self.paint_reveal(root) {
            // Ended by itself: everything at rest, the line once every
            // number tied to the grade has finished (the maintainer,
            // 2026-11-29: "the announcer line could wait for the
            // animation to finish before playing"), after its beat.
            self.show_all(root);
            if beat > 0.0 {
                self.say_at = Some(self.age + beat);
            } else {
                self.tell_landed(cx, Landed::Revealed);
            }
        }
    }

    /// The reveal's frame at the screen's age put on `root` (nothing
    /// where it is done).
    fn paint_reveal(&mut self, root: &mut Actor) -> bool {
        let Some(r) = self.reveal.as_mut() else {
            return true;
        };
        let age = f64::from(self.age);
        // Under reduced motion the same moments, drawn still: the grade in
        // place, the numbers without counting (`Schedule::still_at`).
        let (grade, look, share, count) = if self.env.reduced() {
            let f = r.schedule.still_at(age, &r.data.shares);
            if f.done {
                return true;
            }
            let look = super::results_reveal::still_look(&f, &r.timing);
            (f.grade, look, f.share, 1.0)
        } else {
            let f = r.schedule.at(age, &r.data.shares);
            if f.done {
                return true;
            }
            let look = super::results_reveal::look(&f, &r.timing);
            (f.grade, look, f.share, f.count)
        };
        // A score counts from the opening; a percent with the wheel.
        let shown = |c: &super::data::Counted| if c.at_once { count } else { share };
        let (score, stats) = (
            r.data.score.map(|c| c.text_at(shown(&c))),
            r.data
                .stats
                .iter()
                .map(|c| c.map(|c| c.text_at(shown(&c))))
                .collect::<Vec<_>>(),
        );
        r.shown = Some(grade);
        // The grade reached, under the wheel (what the screen says it is).
        let reached = r.data.ladder.get(grade).cloned().unwrap_or_default();
        let (ladder, timing) = (r.tape.clone(), r.timing);
        if let Some(b) = hit::find_mut(root, "ScoreBox") {
            let first = reached.split_once(' ').map_or(reached.as_str(), |(a, _)| a);
            set_text(b, "Grade", &String::from(UiText::data(first)));
        }
        self.show_wheel(root, &ladder, &look, &timing);
        self.show_numbers(root, score.as_deref(), &stats);
        self.show_after(root, look.after);
        false
    }

    /// Everything shown as built, the shell told: the reveal's end, or a
    /// press that skipped it, or another screen over this one.
    fn finish_reveal(&mut self, root: &mut Actor, cx: &mut Cx, how: Landed) {
        self.show_all(root);
        self.say_at = None;
        self.tell_landed(cx, how);
        // A stage's standings too: at their end (round SR).
        self.stage_skip(root);
    }

    /// Everything shown as built, the reveal over (the shell not told).
    fn show_all(&mut self, root: &mut Actor) {
        if self.reveal.take().is_some() {
            if let Some(w) = hit::find_mut(root, "GradeWheel") {
                w.visible = false;
            }
            let grade = self.data.grade.clone();
            if let Some(b) = hit::find_mut(root, "ScoreBox") {
                let first = grade.split_once(' ').map_or(grade.as_str(), |(a, _)| a);
                set_text(b, "Grade", &String::from(UiText::data(first)));
                if let Some(g) = part(b, "Grade") {
                    g.visible = true;
                }
            }
            if let Some(g2) = hit::find_mut(root, "Grade2") {
                g2.visible = true;
            }
            let score = self.data.score.clone();
            let stats: Vec<Option<String>> =
                self.data.stats.iter().map(|(_, v)| Some(v.clone())).collect();
            self.show_numbers(root, Some(&score), &stats);
            self.show_after(root, 1.0);
        }
    }

    /// The shell told, once, that the grade landed, and `how`; covered
    /// once it had (D4: Settings opened over the results after it, its
    /// voice stopped; review 5, M4), told once more as covered.
    fn tell_landed(&mut self, cx: &mut Cx, how: Landed) {
        let covered = how == Landed::Covered;
        if std::mem::replace(&mut self.landed, true)
            && (!covered || std::mem::replace(&mut self.covered, true))
        {
            return;
        }
        self.covered |= covered;
        self.env.state.borrow_mut().landed = how;
        if let Some(landed) = self.actions.landed.clone() {
            let env = self.env.clone();
            landed(&env, cx);
        }
    }

    /// The wheel as `look` has it (`wheel` in places of its tape,
    /// `ladder`: the laps, then the ruleset's grades): the two grades in
    /// its window, each where the grade stands at rest, moved along the
    /// wheel ([`super::results_reveal::place`]), its color `flash` of the
    /// way to white and at `alpha`; under reduced motion's placeholder,
    /// that alone.
    fn show_wheel(
        &self,
        root: &mut Actor,
        ladder: &[String],
        look: &super::results_reveal::GradeLook,
        timing: &super::results_reveal::RevealTiming,
    ) {
        let (wheel, flash) = (look.wheel, look.flash);
        let gold = self.env.color("Gold");
        let color: [f32; 4] = std::array::from_fn(|i| {
            if i == 3 {
                gold[3] * look.alpha.clamp(0.0, 1.0)
            } else {
                gold[i] + (1.0 - gold[i]) * flash.clamp(0.0, 1.0)
            }
        });
        let Some(w) = hit::find_mut(root, "GradeWheel") else {
            return;
        };
        let top = ladder.len().saturating_sub(1);
        let first = (wheel.floor().max(0.0) as usize).min(top);
        for i in 0..2 {
            let g = first + i;
            let grade = if look.placeholder {
                if i == 0 {
                    super::results_reveal::PLACEHOLDER
                } else {
                    ""
                }
            } else {
                ladder
                    .get(g)
                    .filter(|_| g <= top)
                    .map_or("", String::as_str)
            };
            let (_, fit) = grade_fit(grade);
            let line = 64.0 * fit;
            let words = grade.split_once(' ');
            let d = super::results_reveal::place(g, wheel, timing);
            // The grade's lines placed in the window as the score box
            // places them about the grade's middle.
            let lines = [
                (
                    words.map_or(grade, |(a, _)| a),
                    if words.is_some() { -line * 0.52 } else { 0.0 },
                ),
                (words.map_or("", |(_, b)| b), line * 0.52),
            ];
            for (name, (text, dy)) in ["A", "B"].iter().zip(lines) {
                let slot = format!("Wheel{name}{i}");
                if let Some(a) = hit::find_mut(w, &slot) {
                    set_text(a, &slot, &String::from(UiText::data(text)));
                    call(a, "zoom", &[fit]);
                    call(a, "xy", &[0.0, d + dy]);
                    call(a, "diffuse", &color);
                }
            }
        }
    }

    /// The big number and the stats' counted values (`None`: as built).
    fn show_numbers(&self, root: &mut Actor, score: Option<&str>, stats: &[Option<String>]) {
        if let Some(score) = score
            && let Some(b) = hit::find_mut(root, "ScoreBox")
        {
            set_text(b, "Score", score);
        }
        for (i, v) in stats.iter().enumerate() {
            if let Some(v) = v {
                let name = format!("StatValue{i}");
                if let Some(a) = hit::find_mut(root, &name) {
                    set_text(a, &name, v);
                }
            }
        }
    }

    /// The lamp and the next letter's line, `alpha` of the way in (they
    /// come in as the grade lands).
    fn show_after(&self, root: &mut Actor, alpha: f32) {
        for name in ["Lamp", "NextGrade"] {
            if let Some(a) = hit::find_mut(root, name) {
                call(a, "basealpha", &[alpha.clamp(0.0, 1.0)]);
            }
        }
    }

    /// Whether `input` is a press that skips the reveal (any key or
    /// button, a tap, a click); a pointer's press swallows the rest of
    /// its gesture.
    fn skips(&mut self, input: &Input) -> Option<bool> {
        use crate::Gesture;
        if self.swallow
            && let Input::Pointer { gesture, .. } = input
        {
            if matches!(
                gesture,
                Gesture::Tap
                    | Gesture::Release
                    | Gesture::DragEnd { .. }
                    | Gesture::Flick { .. }
                    | Gesture::Cancel
            ) {
                self.swallow = false;
            }
            return Some(false);
        }
        // Revealing, or a stage's standings moving (round SR), or its
        // view's move to them still due (review 7: under reduced motion
        // they are at rest by then).
        if self.reveal.is_none() && !self.stage_moving() && !self.stage_auto_due() {
            return None;
        }
        match input {
            Input::Pointer {
                gesture: Gesture::Press,
                ..
            } => Some(true),
            Input::Menu { repeat: false, .. } | Input::Activate { .. } => Some(false),
            // A modifier alone is a shortcut begun (Settings' Ctrl+Comma
            // lands the grade covered, not skipped).
            Input::Key(k)
                if k.down
                    && !k.repeat
                    && !k.composing
                    && !super::prompt::modifier_only(&k.key) =>
            {
                Some(false)
            }
            _ => None,
        }
    }
}

impl Drop for ResultsScreen {
    fn drop(&mut self) {
        // A stage's standings go with its results.
        if self.stage.is_some()
            && let Ok(mut st) = self.env.state.try_borrow_mut()
        {
            st.stage = None;
        }
        // A grade being revealed goes with them too.
        if self.reveal.is_some()
            && let Ok(mut st) = self.env.state.try_borrow_mut()
        {
            st.revealing = false;
        }
    }
}

impl Screen for ResultsScreen {
    fn shared_bars(&self) -> bool {
        true
    }

    fn settings_target(&self) -> Option<String> {
        self.settings.as_ref().map(|_| SETTINGS.to_string())
    }

    fn presentation(&self) -> Option<crate::look::Presentation<'_>> {
        Some(self.env.presentation())
    }

    /// The header's name of the screen, the grade (QUIT for a quit), the
    /// score, the full combo's lamp, FAILED.
    fn spot(&self, what: crate::Mark) -> Option<crate::Spot> {
        use crate::Mark;
        Some(match what {
            Mark::Screen => crate::Spot::new("Header", &["Title"]),
            Mark::Grade => crate::Spot::new("ScoreBox", &["Grade"]),
            Mark::Score => crate::Spot::new("ScoreBox", &["Score"]),
            Mark::Lamp if self.data.lamp.is_some() => crate::Spot::new("Lamp", &[]),
            Mark::Failed if self.data.failed => crate::Spot::new("Failed", &[]),
            _ => return None,
        })
    }

    fn name(&self) -> &str {
        "results"
    }

    fn build(&mut self, cx: &mut Cx) -> Actor {
        self.env.state.borrow_mut().over += 1;
        self.place(cx.viewport().screen);
        let root = self.make_root(cx);
        self.publish();
        root
    }

    /// Waiting on the player once its grade has landed and its standings
    /// are at rest (round PA2): Settings' pictures are drawn ahead then.
    fn waiting(&self) -> Waiting {
        if self.landed && !self.stage_moving() && !self.stage_auto_due() {
            Waiting::OnPlayer
        } else {
            Waiting::NotYet
        }
    }

    /// Frames until it has settled (its clock is the frames'), its grade
    /// landed and its line told (the beat after the reveal, `say_at`, is
    /// counted on the frames too: without them it would wait for an
    /// event).
    fn animating(&self) -> bool {
        self.age < SETTLE
            || self.reveal.is_some()
            || self.stage_moving()
            || self.stage_auto_due()
            || self.say_at.is_some_and(|_| !self.landed)
            || self.live.animating(&self.env)
    }

    /// Covered by another screen: the grade shown as it is (coming back,
    /// everything is there).
    fn shown(&mut self, shown: bool, root: &mut Actor, cx: &mut Cx) {
        if !shown {
            self.finish_reveal(root, cx, Landed::Covered);
        }
    }

    /// The controller's walk (Down and Up along one list): Song list,
    /// focused first, then the bar's other buttons, More, a replay's
    /// button on top, the offset editor, Back; so a walk from the first
    /// focus reaches every control (Up from Song list enters the chrome).
    fn focusables(&self) -> Vec<Focusable> {
        let bar = self.bar_buttons();
        let mut v: Vec<Focusable> = vec![Focusable::new("SongList")];
        v.extend(
            bar.iter()
                .filter(|(name, _, _)| *name != "SongList")
                .map(|(name, _, _)| Focusable::new(*name)),
        );
        v.extend(self.stage_focusables());
        v.push(Focusable::new("More"));
        if !self.replay_in_bar() && self.actions.replay.is_some() {
            v.push(Focusable::new("WatchReplay"));
        }
        v.extend(OFFSET_BUTTONS.into_iter().map(Focusable::new));
        v.push(Focusable::new("Back"));
        v
    }

    fn update(&mut self, dt: f32, root: &mut Actor, cx: &mut Cx) {
        self.live.tick(root, "Wordmark", &self.env, cx);
        let settling = self.age < SETTLE;
        self.age += dt;
        // Settled: focus back on Song list, whatever a tap meanwhile moved
        // it to.
        if settling && self.age >= SETTLE {
            cx.focus("SongList");
        }
        if self.place(cx.viewport().screen) {
            self.scroll = 0.0;
            let left = root.tween_time_left();
            *root = self.make_root(cx);
            super::relaid(root, left, cx);
            self.publish();
        }
        if self.env.state.borrow().screen != "results" {
            self.publish();
        }
        self.reveal_step(root, cx);
        self.env.state.borrow_mut().revealing = self.reveal.is_some();
        self.stage_update(root, cx);
    }

    fn wake_at(&self) -> Option<f64> {
        self.stage_wake_at()
    }

    fn guards_leaving(&self) -> bool {
        self.stage_guards()
    }

    fn message(&mut self, m: &crate::Message, root: &mut Actor, cx: &mut Cx) {
        self.stage_message(m, cx);
        if m.name == crate::controller_hints::CHANGED {
            let left = root.tween_time_left();
            *root = self.make_root(cx);
            super::relaid(root, left, cx);
            self.publish();
        }
        if let Some(id) = super::menu_pick(m, "Results.More") {
            self.input(&Input::Activate { name: id.into() }, root, cx);
        }
    }

    fn input(&mut self, input: &Input, root: &mut Actor, cx: &mut Cx) -> Handled {
        // Settings opened over the results (`settings_target`).
        if let Input::Activate { name } = input
            && name == SETTINGS
            && let Some(open) = self.settings.clone()
        {
            let env = self.env.clone();
            open(&env, cx);
            return Handled::Yes;
        }
        // Keys and pads held or mashed at the song's end, and any held
        // key's repeat, are let go.
        let settling = self.age < SETTLE;
        match input {
            Input::Menu { repeat, .. } if settling || *repeat => return Handled::Yes,
            Input::Key(k) if k.down && (settling || k.repeat) => return Handled::Yes,
            // Taps too: on a phone the play's touch lanes covered the
            // screen, and a tap mashed at the end lands on a button.
            Input::Activate { .. } if settling => return Handled::Yes,
            _ => {}
        }
        // The grade being revealed: any press shows everything at once,
        // and does nothing else (round AN).
        if self.say_at.is_some() && self.reveal.is_none() {
            self.say_at = None;
            self.tell_landed(cx, Landed::Revealed);
        }
        if let Some(pointer) = self.skips(input) {
            // A press on a tab stops a stage's view moving to its
            // standings by itself, and does what it says too (round RT).
            let tab = self.stage_tab_press(input, cx);
            if self.reveal.is_some() {
                self.finish_reveal(root, cx, Landed::Skipped);
                self.swallow = pointer;
                self.env.state.borrow_mut().revealing = false;
            } else if self.stage_skip(root) {
                self.swallow = pointer;
            }
            if tab {
                // A tap's own: its tap comes as the tab's activation.
                self.swallow = false;
                if !matches!(input, Input::Pointer { .. }) {
                    self.stage_input(input, root, cx);
                }
            }
            return Handled::Yes;
        }
        if let Some(h) = self.stage_input(input, root, cx) {
            return h;
        }
        match input {
            Input::Menu { action, .. } if action.is_direction() && !cx.menu_from_keyboard() => {
                self.controller_focus(*action, root, cx);
                Handled::Yes
            }
            // A phone's column scrolls: by Up and Down, a wheel, a drag.
            Input::Menu {
                action: MenuAction::Up | MenuAction::Down,
                ..
            } if self.compact => {
                let down = matches!(
                    input,
                    Input::Menu {
                        action: MenuAction::Down,
                        ..
                    }
                );
                let before = self.scroll;
                self.scroll_by(if down { 80.0 } else { -80.0 }, root);
                if self.scroll != before {
                    Handled::Yes
                } else {
                    Handled::No
                }
            }
            Input::Wheel {
                target: Some(t),
                delta,
                ..
            } if self.compact && t.within("ResultsClip") => {
                self.scroll_by(delta[1] / self.zoom, root);
                Handled::Yes
            }
            Input::Pointer {
                target: Some(t),
                gesture: crate::Gesture::Drag { delta },
                ..
            } if self.compact && t.within("ResultsClip") => {
                self.scroll_by(-delta[1] / self.zoom, root);
                Handled::Yes
            }
            Input::Menu { action, .. } => match action {
                MenuAction::More => {
                    self.open_more(cx);
                    Handled::Yes
                }
                MenuAction::Left | MenuAction::Previous | MenuAction::Right | MenuAction::Next => {
                    self.bar_focus(*action, root, cx);
                    Handled::Yes
                }
                MenuAction::Back => {
                    self.song_list(cx);
                    Handled::Yes
                }
                // A pad's Select (Y) retries, as the old results' Start
                // did; not Tab (it changes the style on song select: a
                // key that does that must not restart a song here).
                MenuAction::Select => {
                    if !cx.menu_from_keyboard() {
                        self.retry(cx);
                    }
                    Handled::Yes
                }
                // Start activates what has focus (Song list at first).
                _ => Handled::No,
            },
            Input::Key(k) if k.down && !k.repeat && !k.composing => {
                if k.key.eq_ignore_ascii_case("r")
                    && !k.modifiers.command()
                    && !matches!(self.data.kind, ResultsKind::Kept | ResultsKind::Summary)
                {
                    self.retry(cx);
                    Handled::Yes
                } else if k.key.eq_ignore_ascii_case("v")
                    && !k.modifiers.command()
                    && self.data.kind != ResultsKind::Replay
                {
                    self.watch_replay(cx);
                    Handled::Yes
                } else if k.key == "Backspace" {
                    self.song_list(cx);
                    Handled::Yes
                } else {
                    Handled::No
                }
            }
            Input::Activate { name } => {
                let current = self.data.offset.map_or(0.0, |o| o.current);
                match name.as_str() {
                    "More" => self.open_more(cx),
                    "SongList" | "Back" => self.song_list(cx),
                    "Retry" => self.retry(cx),
                    "WatchReplay" => self.watch_replay(cx),
                    "OffsetDown" => self.set_offset(current - 0.001, root, cx),
                    "OffsetUp" => self.set_offset(current + 0.001, root, cx),
                    "UseMean" => {
                        if let Some(s) = self.data.offset.and_then(|o| o.suggested) {
                            self.set_offset(s, root, cx);
                        }
                    }
                    "ResetOffset" => self.set_offset(0.0, root, cx),
                    _ => {}
                }
                Handled::Yes
            }
            _ => Handled::No,
        }
    }
}
