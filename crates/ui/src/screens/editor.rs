//! The chart editor (`docs/plans/editor.md`, steps 3 and 4): a song's
//! chart on a field that scrolls under a fixed cursor line, later beats
//! below, the beat grid at the snap, the timing's markers beside it; a
//! side panel says where the cursor is and what is there; the footer
//! the keys. The editing itself is [`Editor`]'s (`state::editor`); the
//! shell loads the song, saves it, plays its music and its playtests
//! ([`EditorHost`]).
//!
//! A shell that can ([`EditorHost::skin_field`]) draws the notes in the
//! player's noteskin as play draws them, paused at the cursor
//! ([`editor_field`]); the screen draws over them what must read
//! exactly: the grid, a tick at each note's row, the tails, the
//! selection, the markers and the cursor line. Rows are evenly spaced
//! by beat (the edit view, at the zoom; raised at dense snaps so the
//! rows stay a third of a note apart), or where play has them (the
//! play view, V: the player's speed, the timing's changes, Reverse).
//! Elsewhere (the harness), and as the compact field (F), notes are
//! their lanes' arrows on plates colored by their beat, as StepMania's
//! editor colors them, drawn with the menus' actors.
//!
//! Keys, after StepMania's editor: ↑↓ move by the snap (Shift selects),
//! ←→ change the snap, Page Up/Down a measure, Home/End the start and the
//! end; the number keys are the lanes (pressed: a note placed or taken
//! away; held while the cursor moves: a hold, or a roll with the roll
//! tool); N the next note tool; Space or Enter listen from the cursor;
//! P play from the cursor (Shift: autoplayed); T the timing at the
//! cursor; B its BPM; I the song, C the chart; Tab the menu; ⌘/Ctrl Z
//! undo (with Shift redo), C, X, V, A copy, cut, paste, select all, S
//! save; Delete deletes the selection, M mirrors it, [ ] or Alt ↑↓ move
//! it by the snap; − and = zoom; V the view, F the compact field;
//! Escape leaves (asking when unsaved).
//! K turns the metronome on or off, Shift K the assist clap; Y is tapped
//! along to the music, Shift Y sets the BPM tapped ([`sound`]). G shows
//! or hides the audio view (the music's waveform and spectrogram beside
//! the lanes, on the field's rows), Shift G cycles what it shows
//! ([`audio`]). W A S D move as the arrows do.
//! R records the lanes played along to the music from the cursor (over
//! the selection when there is one), on the snap's rows; Shift R adds to
//! the notes there; R, Escape or a tap stops ([`record`]).
//! A controller moves and changes the snap with its directions, listens
//! with Start and opens the menu with Select. A pointer places a note
//! with a tap on a lane and a hold with a drag along one, moves the
//! cursor with a tap left of the lanes and scrolls with the wheel.
//! With reduced motion the field jumps to the cursor instead of gliding.

use super::numbers::{Format as NumberFormat, Number, Numbers};
use ddi_engine::MenuInput as HintAction;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use ddi_actor::{Actor, Kind, Rgba};
use ddi_chart::{DisplayBpm, Glyph, NoteKind, Quantization, TICKS_PER_BEAT, Tick};
use ddi_engine::transform::Turn;

use super::dialog::{ActionsDialog, ConfirmDialog};
use super::editor_dialogs::{SubmitFn, ValueDialog};
use super::editor_field::{self, FieldPicture, FieldView, Mapping, SkinField};
use super::{Env, footer, frame, ground, header, left, named, pick, right};
use crate::gesture::{Gesture, WheelKind};
use crate::hit;
use crate::look::{Spec, call, quad, quad_at, with_alpha};
use crate::message::{Message, Param};
use crate::nav::MenuAction;
use crate::screen::{Cx, Handled, Input, Screen, Waiting};
use crate::state::editor::audio::Analysis;
use crate::state::editor::overview::Overview;
use crate::state::editor::{
    ChartInfo, Editor, MEASURE, NoteTool, Retime, Segment, SegmentKind, SongInfo, autosave,
    trim_number,
};
use ddi_l10n::UiText;
use ddi_l10n::msg::common;
use ddi_l10n::msg::editor as em;

/// Broadcast when a dialog changed the song: the screen draws it again.
pub const CHANGED: &str = "EditorChanged";
/// Broadcast by the shell when a save ended: `Revision` (the
/// [`Editor::revision`] saved, -1 for none) on success, `Error` (text)
/// on failure.
pub const SAVED: &str = "EditorSaved";

/// [`SAVED`]: the song is saved, at `revision`.
pub fn saved(revision: Option<u64>) -> Message {
    Message::new(SAVED).with("Revision", Param::Int(revision.map_or(-1, |r| r as i64)))
}

/// [`SAVED`]: why the song is not saved.
pub fn save_failed(error: impl Into<String>) -> Message {
    Message::new(SAVED).with("Error", Param::Str(error.into()))
}

/// Broadcast by the shell when an autosave ([`EditorCall::Autosave`])
/// could not be kept (storage full, a folder that cannot be written):
/// `Error` says why. The editor says so once, since a crash or a closed
/// tab would then lose the changes, and tries again.
pub const AUTOSAVE_FAILED: &str = "Editor.AutosaveFailed";

/// [`AUTOSAVE_FAILED`] with why.
pub fn autosave_failed(error: impl Into<String>) -> Message {
    Message::new(AUTOSAVE_FAILED).with("Error", Param::Str(error.into()))
}

/// What the editor asks of its shell.
#[derive(Clone, Debug, PartialEq)]
pub enum EditorCall {
    /// Play the music from song second `from` (inside the press: the web
    /// starts sound only there).
    Listen {
        from: f64,
    },
    /// Play the music from song second `from` to record along to it
    /// (inside the press, as `Listen`): the metronome clicks before
    /// `count_in` even when it is off.
    Record {
        from: f64,
        count_in: f64,
    },
    Stop,
    /// Save the song where it came from (the shell broadcasts [`SAVED`]).
    Save {
        revision: Option<u64>,
    },
    /// Save a copy elsewhere: a download on the web, a folder picked on
    /// desktop; as `.sm` (only when nothing would be lost) or `.ssc`.
    Export {
        sm: bool,
    },
    /// Play the chart shown as it is now, from the cursor or the start,
    /// autoplayed or not; back to the editor after. Never kept in the
    /// play history.
    Playtest {
        from_cursor: bool,
        auto: bool,
    },
    /// The editor is left (stop the music, forget the autosave).
    Leave,
    /// Keep the song as edited (`state::editor::autosave`): every
    /// [`autosave::EVERY`] seconds while there are unsaved changes; a
    /// save that ends well, or leaving, forgets it.
    Autosave,
    /// What sounds along the music changed while it plays (the editor's
    /// [`Editor::sounds`], or what they come from: the song, the chart;
    /// `ddi_session::listen::Cues::of`). A listen asked for reads them
    /// too.
    Cues,
}

/// The shell's side of the editor.
pub trait EditorHost {
    fn call(&self, call: EditorCall, editor: &Editor, cx: &mut Cx);

    /// The song second heard while the music plays, `None` once it
    /// stopped.
    fn music_time(&self) -> Option<f64> {
        None
    }

    /// The song second heard at host time `host` (seconds on the clock
    /// keys' and controllers' time stamps are on) while the music plays,
    /// as a play judges a press then (`ddi_session::listen::Listener::
    /// heard_at`).
    fn heard_at(&self, _host: f64) -> Option<f64> {
        None
    }

    /// What recording reads lanes from: a play's bindings for `layout`
    /// ([`RecordInput`]); `None`: the default keys.
    fn record_input(&self, _layout: &ddi_chart::Layout) -> Option<RecordInput> {
        None
    }

    /// The music's analysis (its overview, waveform and spectrogram),
    /// once made from the music decoded for listening
    /// (`state::editor::audio`).
    fn audio(&self) -> Option<Rc<Analysis>> {
        None
    }

    /// The analysis is being made: the screen asks again soon.
    fn audio_coming(&self) -> bool {
        false
    }

    /// The audio view's picture to show as the texture
    /// [`audio::SOURCE`] from now on (`None`: none); told only when it
    /// changes.
    fn show_audio(&self, _picture: Option<&audio::AudioPicture>) {}

    /// Seconds on any clock, to measure what drawing costs (`None`: no
    /// clock).
    fn clock(&self) -> Option<f64> {
        None
    }

    /// The shell draws the field in the player's skin, as
    /// [`EditorHost::show_field`] says, with this scroll; `None`: the
    /// screen draws the notes on plates.
    fn skin_field(&self) -> Option<SkinField> {
        None
    }

    /// What the shell draws for the field from now on (into the texture
    /// [`editor_field::SOURCE`]); `None`: nothing (the plates drawn, the
    /// screen gone). Told only when it changes, with the song (whose
    /// chart a skin's Lua is told of).
    fn show_field(&self, _picture: Option<Rc<FieldPicture>>, _editor: &Editor) {}
}

/// What the shell can do with the song.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EditorPlace {
    /// Where saving puts the song ("Songs/Pack/Song/song.ssc"); `None`:
    /// it cannot be saved there (a bundled song).
    pub save: Option<String>,
    /// Saving replaces what the song was read from, and a question is
    /// asked first, naming the file replaced (desktop: its path; the
    /// web: empty, the song stored in the browser); `None`: saved
    /// without asking.
    pub confirm: Option<String>,
    /// A new song never saved: leaving without saving drops the song
    /// too (on desktop its folder); `false` once saved.
    pub new_song: bool,
}

/// What the screen shows, for the shells' debug views and tests.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EditorView {
    pub song: String,
    pub chart: usize,
    pub charts: usize,
    pub layout: String,
    pub cursor: i64,
    pub snap: i64,
    pub tool: String,
    pub notes: usize,
    pub selection: Option<(i64, i64)>,
    pub dirty: bool,
    pub listening: bool,
    pub can_undo: bool,
    pub can_redo: bool,
    /// The markers' texts at the cursor.
    pub segments: Vec<String>,
    /// The tick drawn at the cursor line (it glides to the cursor).
    pub shown: f64,
    /// "edit" or "play" ([`FieldView`]).
    pub view: String,
    /// The notes are drawn on plates (the compact field, or a shell
    /// that draws no skin).
    pub plates: bool,
    /// A beat's height at the cursor line, virtual pixels.
    pub beat_h: f32,
    /// The metronome and the assist clap are on ([`Editor::sounds`]).
    pub metronome: bool,
    pub clap: bool,
    /// The taps of tap-to-tempo, and the BPM they say.
    pub taps: usize,
    pub tapped: Option<f64>,
    /// The music's overview's bins (0 until it is made).
    pub overview: usize,
    /// The take being recorded, else the last ([`record`]).
    pub record: Option<RecordView>,
    /// The audio view ([`audio`]).
    pub audio: audio::AudioDebug,
}

/// A note's plate color by its beat (StepMania's editor's: 4th red, 8th
/// blue, 12th purple, 16th yellow, …), unless the look names
/// `Editor.Quant.<n>`.
fn quant_color(env: &Env, q: Quantization) -> Rgba {
    let (name, default) = match q {
        Quantization::N4 => ("4", [0.92, 0.25, 0.3, 1.0]),
        Quantization::N8 => ("8", [0.25, 0.45, 0.95, 1.0]),
        Quantization::N12 => ("12", [0.68, 0.3, 0.9, 1.0]),
        Quantization::N16 => ("16", [0.95, 0.82, 0.2, 1.0]),
        Quantization::N24 => ("24", [0.95, 0.45, 0.75, 1.0]),
        Quantization::N32 => ("32", [0.95, 0.6, 0.2, 1.0]),
        Quantization::N48 => ("48", [0.3, 0.85, 0.9, 1.0]),
        Quantization::N64 => ("64", [0.35, 0.8, 0.4, 1.0]),
        Quantization::N192 => ("192", [0.6, 0.6, 0.65, 1.0]),
    };
    env.look
        .color(&format!("Editor.Quant.{name}"))
        .unwrap_or(default)
}

/// The arrow a lane's glyph points (`Glyph::Arrow`: 0 left, 90 up).
fn glyph_text(glyph: &Glyph) -> &'static str {
    match glyph {
        Glyph::Arrow { rotation_deg } => {
            let a = (rotation_deg.rem_euclid(360.0) / 45.0).round() as i32 % 8;
            ["←", "↖", "↑", "↗", "→", "↘", "↓", "↙"][a as usize]
        }
        Glyph::Center => "●",
        _ => "●",
    }
}

/// Song seconds as `m:ss.mmm` (negative before the music).
fn clock(seconds: f64) -> String {
    let sign = if seconds < 0.0 { "-" } else { "" };
    let s = seconds.abs();
    let m = (s / 60.0).floor();
    format!("{sign}{}:{:06.3}", m as i64, s - m * 60.0)
}

/// Where things are, from the screen's size.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Geometry {
    size: [f32; 2],
    zoom: f32,
    compact: bool,
    /// The field's area, `[x, y, w, h]`.
    field: [f32; 4],
    /// The panel's.
    panel: [f32; 4],
    /// The music's overview's strip ([`sound`]).
    overview: [f32; 4],
    /// The audio view ([`audio`]): beside the lanes, or behind them.
    audio: [f32; 4],
    audio_behind: bool,
    /// The lanes' left edge, a lane's width.
    lanes_x: f32,
    lane_w: f32,
    /// Where the cursor line is, from the top.
    line_y: f32,
    beat_h: f32,
    /// The field in the surface's physical pixels (whole ones: the
    /// skin's texture), where the virtual screen's origin is in them,
    /// and physical pixels a virtual one.
    pixels: [f32; 4],
    origin: [f32; 2],
    scale: f32,
}

/// `rect` (virtual pixels) on whole physical pixels, `[x, y, w, h]`:
/// `origin` is where the virtual screen's origin is in them, `scale`
/// physical pixels a virtual one.
fn whole_pixels(rect: [f32; 4], origin: [f32; 2], scale: f32) -> [f32; 4] {
    let [x, y, w, h] = rect;
    let px = |v: f32, o: f32| (o + v * scale).round();
    let (x0, y0) = (px(x, origin[0]), px(y, origin[1]));
    let (x1, y1) = (px(x + w, origin[0]), px(y + h, origin[1]));
    [x0, y0, x1 - x0, y1 - y0]
}

impl Geometry {
    /// A picture of texture `texture` on the whole physical pixels
    /// `rect`, where a shell draws it.
    fn picture(&self, name: &str, rect: [f32; 4], texture: u32) -> Actor {
        let [px, py, pw, ph] = rect;
        let (x, y) = (
            (px - self.origin[0]) / self.scale,
            (py - self.origin[1]) / self.scale,
        );
        let (w, h) = (pw / self.scale, ph / self.scale);
        let mut a = named(Kind::Sprite(ddi_actor::Sprite::quad([w, h])), name);
        if let Kind::Sprite(s) = &mut a.kind {
            s.texture = texture;
        }
        call(&mut a, "xy", &[x + w / 2.0, y + h / 2.0]);
        a
    }

    /// A note's plate: its width and height.
    fn head(&self) -> (f32, f32) {
        let size = (self.lane_w * 0.82).min(44.0);
        (size, (size * 0.62).max(12.0))
    }
}

/// What the footer shows: the lanes' count, whether the screen is compact.
type FooterKey = (u8, bool);

/// What the overview's strip shows: the music's analysis, the seconds it
/// spans, its place.
type StripKey = (Option<*const Overview>, (f64, f64), [f32; 4]);

/// A drag along a lane (a hold being drawn).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Drag {
    lane: Option<u8>,
    from: Tick,
    to: Tick,
    moved: bool,
}

/// The chart editor's screen.
pub struct EditorScreen {
    /// The header's wordmark's clock.
    live: super::Live,
    env: Env,
    editor: Rc<RefCell<Editor>>,
    host: Option<Rc<dyn EditorHost>>,
    place: EditorPlace,
    geo: Geometry,
    /// The tick drawn at the cursor line.
    shown: f64,
    /// What the field was last drawn for.
    drawn: Option<(f64, u64)>,
    /// What the footer and the overview's strip were last drawn for:
    /// neither follows the cursor, so a step leaves them.
    footer_for: Option<FooterKey>,
    strip_for: Option<StripKey>,
    /// Bumped by every change: the field and the panel are drawn again.
    version: u64,
    held: Vec<u8>,
    controller_lane: u8,
    controller_anchor: Option<(u8, Tick)>,
    range_anchor: Option<Tick>,
    shift: bool,
    retime: Rc<Cell<Retime>>,
    listening: bool,
    drag: Option<Drag>,
    /// Zoom of the beat's height, a power of two.
    zoom_steps: i32,
    /// Trackpad scroll not yet a step.
    scroll: f32,
    status: String,
    /// The revision last kept by the autosave, and when (the UI's
    /// seconds).
    autosaved: (Option<u64>, f64),
    /// The metronome's, the taps' and the overview's ([`sound`]).
    sound: sound::SoundTools,
    /// Recording's ([`record`]).
    record: record::Recorder,
    /// The audio view's ([`audio`]).
    audio: audio::AudioView,
    /// The field's view, and whether the notes are on plates (the
    /// compact field) where the shell draws the skin.
    view: FieldView,
    plates: bool,
    /// The shell draws the skin, with this scroll.
    skin: Option<SkinField>,
    /// The skin's texture, the picture the shell was given last.
    texture: u32,
    pictured: Option<Rc<FieldPicture>>,
    /// While listening: the second heard, the tick the music's notes
    /// were passed to, and the skin's events (numbered by `seq`).
    heard: Option<f64>,
    passed_to: Option<f64>,
    events: Vec<ddi_engine::frame::SkinEvent>,
    seq: u64,
    /// The editor was left: the shell draws no field any more.
    left: bool,
    /// The leave question's Save was chosen: once the save ends well the
    /// editor is left (`true`: and the game quits).
    after_save: Option<bool>,
    /// A failed autosave was said ([`AUTOSAVE_FAILED`]): not again until
    /// the song is saved.
    autosave_said: bool,
}

impl EditorScreen {
    pub fn new(env: Env, editor: Editor, place: EditorPlace) -> EditorScreen {
        EditorScreen::shared(env, Rc::new(RefCell::new(editor)), place)
    }

    /// On an editor the shell keeps (the web's, across a playtest's
    /// page).
    pub fn shared(env: Env, editor: Rc<RefCell<Editor>>, place: EditorPlace) -> EditorScreen {
        EditorScreen {
            live: Default::default(),
            env,
            editor,
            host: None,
            place,
            geo: Geometry::default(),
            shown: 0.0,
            drawn: None,
            footer_for: None,
            strip_for: None,
            version: 0,
            held: Vec::new(),
            controller_lane: 0,
            controller_anchor: None,
            range_anchor: None,
            shift: false,
            retime: Rc::new(Cell::new(Retime::KeepBeats)),
            listening: false,
            drag: None,
            zoom_steps: 0,
            scroll: 0.0,
            status: String::new(),
            autosaved: (None, 0.0),
            sound: sound::SoundTools::default(),
            record: record::Recorder::default(),
            audio: audio::AudioView::default(),
            view: FieldView::Edit,
            plates: false,
            skin: None,
            texture: 0,
            pictured: None,
            heard: None,
            passed_to: None,
            events: Vec::new(),
            seq: 0,
            left: false,
            after_save: None,
            autosave_said: false,
        }
    }

    /// With a line in the panel at first ("Recovered …").
    pub fn with_status(mut self, status: &str) -> EditorScreen {
        self.status = status.into();
        self
    }

    pub fn with_host(mut self, host: Rc<dyn EditorHost>) -> EditorScreen {
        self.skin = host.skin_field();
        self.host = Some(host);
        self
    }

    /// The notes are drawn by the shell in the player's skin.
    fn skin_drawn(&self) -> bool {
        self.skin.is_some() && !self.plates
    }

    /// The song being edited, shared with the shell.
    pub fn editor(&self) -> Rc<RefCell<Editor>> {
        self.editor.clone()
    }

    fn call(&self, call: EditorCall, cx: &mut Cx) {
        if let Some(h) = &self.host {
            h.call(call, &self.editor.borrow(), cx);
        }
    }

    fn changed(&mut self) {
        self.version += 1;
    }

    fn say(&mut self, s: impl Into<String>) {
        self.status = s.into();
        self.changed();
    }

    // ---------------------------------------------------------------------
    // Layout and drawing.
    // ---------------------------------------------------------------------

    fn geometry(&self, cx: &Cx) -> Geometry {
        let vp = cx.viewport().screen;
        let (size, zoom) = super::narrow_fit(&self.env, vp);
        let compact = super::is_compact(&*self.env.look, vp) || size[0] < 700.0;
        let env = &self.env;
        let head = env.metric("Header.Height", 64.0);
        let foot = env.metric("Footer.Height", 40.0);
        let margin = if compact { 8.0 } else { 16.0 };
        let upright = size[1] > size[0];
        let lanes = self.editor.borrow().lanes().max(1) as f32;
        // The panel at the right; under the field when held upright.
        let (field, panel) = if upright {
            let ph = (size[1] * 0.3).min(230.0);
            let fh = size[1] - head - foot - ph - 2.0 * margin;
            (
                [margin, head + margin, size[0] - 2.0 * margin, fh],
                [
                    margin,
                    head + margin + fh + margin,
                    size[0] - 2.0 * margin,
                    ph - margin,
                ],
            )
        } else {
            let pw = if compact { 250.0_f32 } else { 360.0 }.min(size[0] * 0.42);
            let fw = size[0] - pw - 3.0 * margin;
            let h = size[1] - head - foot - 2.0 * margin;
            (
                [margin, head + margin, fw, h],
                [margin * 2.0 + fw, head + margin, pw, h],
            )
        };
        let (field, overview) = sound::carve(field, compact);
        let ruler = if compact { 44.0 } else { 64.0 };
        let markers = if compact { 90.0 } else { 150.0 };
        // The audio view's column at the field's left, if it has room.
        let (column, behind) = self.audio_room(field, compact, field[2] - ruler - markers);
        // The lanes in the middle of the room the ruler and the markers
        // leave.
        let room = field[2] - ruler - markers - column;
        let widest = if compact { 48.0 } else { 72.0 };
        let lane_w = (room / lanes).clamp(18.0, widest);
        let lanes_x = field[0] + column + ruler + ((room - lane_w * lanes) / 2.0).max(0.0);
        let audio = if behind {
            [lanes_x, field[1], lane_w * lanes, field[3]]
        } else if column > 0.0 {
            [field[0] + 4.0, field[1], column - 8.0, field[3]]
        } else {
            [0.0; 4]
        };
        let base = if compact { 56.0 } else { 88.0 };
        let mut beat_h = base * 2f32.powi(self.zoom_steps);
        if self.skin_drawn() {
            let step = self.editor.borrow().step();
            beat_h = beat_h.max(editor_field::least_beat_height(step, lane_w));
        }
        // The skin's texture on whole pixels.
        let scale = cx.viewport().scale * zoom;
        let origin = cx.viewport().to_physical([0.0, 0.0]);
        let [x0, y0, pw, ph] = whole_pixels(field, origin, scale);
        Geometry {
            size,
            zoom,
            compact,
            field,
            panel,
            overview,
            audio,
            audio_behind: behind,
            lanes_x,
            lane_w,
            line_y: field[1] + field[3] * 0.28,
            beat_h,
            pixels: [x0, y0, pw.max(1.0), ph.max(1.0)],
            origin,
            scale,
        }
    }

    /// The tick at `y` on the field (the play view: the row drawn
    /// nearest, to a 16th).
    pub(super) fn tick_at_y(&self, y: f32) -> f64 {
        let e = self.editor.borrow();
        let m = self.mapping(e.timing());
        match m.play {
            Some(_) => m.row_at(e.timing(), y, TICKS_PER_BEAT / 4).0 as f64,
            None => m.shown + f64::from((y - m.line_y) / m.beat_h) * TICKS_PER_BEAT as f64,
        }
    }

    /// Where ticks are on the field, `shown` at the cursor line: in the
    /// view's spacing.
    fn mapping(&self, timing: &ddi_chart::TimingMap) -> Mapping {
        let g = &self.geo;
        match (self.view, self.skin.map(|s| s.scroll)) {
            (FieldView::Play, scroll) => {
                let seconds = self
                    .heard
                    .unwrap_or_else(|| editor_field::shown_seconds(timing, self.shown));
                Mapping::play(
                    scroll.unwrap_or_default(),
                    timing,
                    seconds,
                    [g.field[1], g.field[1] + g.field[3]],
                    g.line_y,
                    self.shown,
                    g.beat_h,
                    g.lane_w,
                )
            }
            (FieldView::Edit, _) => Mapping::edit(g.line_y, self.shown, g.beat_h, g.lane_w),
        }
    }

    fn tree(&mut self, cx: &mut Cx) -> Actor {
        self.geo = self.geometry(cx);
        self.attach_texture(cx);
        let g = self.geo;
        let title = {
            let e = self.editor.borrow();
            let t = &e.song().title;
            if t.is_empty() {
                em::title()
            } else {
                em::title_song(UiText::data(t))
            }
        };
        let mut children = vec![
            ground(&self.env, g.size),
            header(&self.env, cx, g.size[0], &title),
        ];
        children.push(super::more_button(&self.env, [g.size[0] - 48.0, 32.0]));
        children.push(self.field());
        self.strip_for = Some(self.strip_key());
        children.push(self.overview_strip());
        children.push(self.overview_marks());
        children.push(self.panel());
        self.footer_for = Some(self.footer_key());
        children.push(self.footer(cx));
        let mut root = Actor::new(Kind::Frame(children));
        call(&mut root, "zoom", &[g.zoom]);
        self.drawn = Some((self.shown, self.version));
        self.send_picture();
        root
    }

    /// The skin's texture, as long as the field is drawn.
    fn attach_texture(&mut self, cx: &mut Cx) {
        if self.skin_drawn() {
            let [_, _, w, h] = self.geo.pixels;
            self.texture = cx.texture(editor_field::SOURCE, w.max(h));
        }
        self.audio_attach(cx);
    }

    /// Tells the shell what to draw for the field when it changed
    /// (nothing once the editor is left).
    fn send_picture(&mut self) {
        let picture = (self.skin_drawn() && !self.left).then(|| self.picture());
        if picture.as_ref() != self.pictured.as_deref() {
            let picture = picture.map(Rc::new);
            if let Some(h) = &self.host {
                h.show_field(picture.clone(), &self.editor.borrow());
            }
            self.pictured = picture;
        }
        self.send_audio();
    }

    /// What the shell draws: the notes in view as a play paused at the
    /// moment shown (running while the music plays), in the texture's
    /// pixels.
    fn picture(&self) -> FieldPicture {
        let g = self.geo;
        let e = self.editor.borrow();
        let timing = e.timing();
        let m = self.mapping(timing);
        let [_, fy, _, fh] = g.field;
        let lanes = e.lanes() as usize;
        let seconds = self
            .heard
            .unwrap_or_else(|| editor_field::shown_seconds(timing, self.shown));
        let holding = if self.listening {
            editor_field::holding(&e, lanes, self.shown)
        } else {
            vec![None; lanes]
        };
        let frame = editor_field::frame(&e, &m, fy, fy + fh, seconds, &holding);
        let [px, py, _, _] = g.pixels;
        let ground = self.env.color("Ground");
        let plate = self.env.color("Plate");
        let a = plate[3] * 0.55;
        let mix = |k: usize| ground[k] * (1.0 - a) + plate[k] * a;
        FieldPicture {
            rect: g.pixels,
            layout: e.layout().id.clone(),
            arrow: g.lane_w * g.scale,
            left: g.origin[0] + g.lanes_x * g.scale - px,
            receptor_y: g.origin[1] + m.line_y * g.scale - py,
            reverse: m.dir() < 0.0,
            frame,
            running: self.listening,
            events: if self.listening {
                self.events.clone()
            } else {
                Vec::new()
            },
            background: [mix(0), mix(1), mix(2), 1.0],
        }
    }

    /// What the footer shows beside the key hints themselves (those are
    /// drawn again when the input changes).
    fn footer_key(&self) -> FooterKey {
        (self.editor.borrow().lanes(), self.geo.compact)
    }

    fn footer(&self, cx: &mut Cx) -> Actor {
        let lanes = self.editor.borrow().lanes();
        let lane_keys = format!("1–{}", lanes.min(10) % 10);
        let (moves, snap, notes, listen, record, play, menu, lane, place, back) = (
            em::hint_move(),
            em::hint_snap(),
            em::hint_notes(),
            em::hint_listen(),
            em::hint_record(),
            em::hint_play(),
            em::hint_menu(),
            em::hint_lane(),
            em::hint_place(),
            common::back(),
        );
        let mut hints: Vec<(Vec<&str>, &str)> = vec![
            (vec!["↑", "↓"], &moves),
            (vec!["←", "→"], &snap),
            (vec![lane_keys.as_str()], &notes),
        ];
        if !self.geo.compact {
            hints.push((vec!["SPACE"], &listen));
            hints.push((vec!["R"], &record));
            hints.push((vec!["P"], &play));
        }
        hints.push((vec!["TAB"], &menu));
        hints.push((vec!["ESC"], &back));
        let hints: Vec<(&[&str], &str)> = hints.iter().map(|(k, l)| (k.as_slice(), *l)).collect();
        let controller: Vec<(&[HintAction], &str)> = vec![
            (&[HintAction::Up, HintAction::Down], &moves),
            (&[HintAction::Left, HintAction::Right], &snap),
            (&[HintAction::Previous, HintAction::Next], &lane),
            (&[HintAction::Confirm], &place),
            (&[HintAction::Start], &listen),
            (&[HintAction::More], &menu),
            (&[HintAction::Back], &back),
        ];
        footer(&self.env, self.geo.size, &hints, &controller, "", &[], cx)
    }

    /// The field: its plate, the beat grid, the selection, the notes
    /// (the skin's picture under the rest, or plates), the markers and
    /// the cursor line.
    fn field(&self) -> Actor {
        let g = self.geo;
        let env = &self.env;
        let e = self.editor.borrow();
        let timing = e.timing();
        let m = self.mapping(timing);
        let y_of = |t: f64| m.y(timing, t);
        let skin = self.skin_drawn();
        let layout = e.layout();
        let lanes = layout.lane_count();
        let [fx, fy, fw, fh] = g.field;
        let mut c = Vec::new();
        c.push(quad_at(
            "Field",
            [fw, fh],
            with_alpha(env.color("Plate"), 0.55),
            [fx + fw / 2.0, fy + fh / 2.0],
        ));
        if skin {
            // The shell's picture, on the whole pixels it is drawn at.
            c.push(g.picture("", g.pixels, self.texture));
        }
        self.audio_layer(&mut c);
        let lanes_w = g.lane_w * lanes as f32;
        for l in 0..lanes {
            if l % 2 == 1 && !skin {
                let mut band = quad("", [g.lane_w, fh], [1.0, 1.0, 1.0, 0.025]);
                call(
                    &mut band,
                    "xy",
                    &[g.lanes_x + (l as f32 + 0.5) * g.lane_w, fy + fh / 2.0],
                );
                c.push(band);
            }
        }
        let (first, last) = m.span(timing, fy, fy + fh);
        // Warps and fakes (no note in them is judged): shaded.
        if skin {
            let regions = timing
                .warps
                .iter()
                .map(|w| (w.tick, w.length, [0.95, 0.35, 0.35, 0.14]))
                .chain(
                    timing
                        .fakes
                        .iter()
                        .map(|f| (f.tick, f.length, [0.6, 0.6, 0.7, 0.16])),
                );
            for (tick, length, color) in regions {
                let (y0, y1) = (y_of(tick.0 as f64), y_of((tick.0 + length.0) as f64));
                let (y0, y1) = (y0.min(y1).max(fy), y0.max(y1).min(fy + fh));
                if y1 > y0 {
                    let mut band = quad("", [lanes_w, y1 - y0], color);
                    call(
                        &mut band,
                        "xy",
                        &[g.lanes_x + lanes_w / 2.0, (y0 + y1) / 2.0],
                    );
                    c.push(band);
                }
            }
        }
        // The selection.
        if let Some((a, b)) = e.selection() {
            let (y0, y1) = (y_of(a.0 as f64), y_of(b.0 as f64));
            let (y0, y1) = (y0.min(y1).max(fy), y0.max(y1).min(fy + fh));
            if y1 >= y0 {
                let mut band = quad(
                    "Selection",
                    [lanes_w + 8.0, (y1 - y0).max(3.0)],
                    with_alpha(env.color("Accent"), 0.22),
                );
                call(
                    &mut band,
                    "xy",
                    &[g.lanes_x + lanes_w / 2.0, (y0 + y1) / 2.0],
                );
                c.push(band);
            }
        }
        // The grid: measures, beats, and the snap's lines when they are
        // far enough apart.
        let step = e.step();
        let beat_h = m.beat_height(timing);
        let snap_px = step as f32 / TICKS_PER_BEAT as f32 * beat_h;
        let grid_step = if snap_px >= 6.0 { step } else { TICKS_PER_BEAT };
        for t in m.rows(timing, fy - 2.0, fy + fh + 2.0, grid_step) {
            let y = y_of(t as f64);
            let (alpha, h) = if t % MEASURE == 0 {
                (0.55, 2.0)
            } else if t % TICKS_PER_BEAT == 0 {
                (0.25, 1.0)
            } else {
                (0.09, 1.0)
            };
            c.push(quad_at(
                "",
                [lanes_w, h],
                [1.0, 1.0, 1.0, alpha],
                [g.lanes_x + lanes_w / 2.0, y],
            ));
            self.audio_line_at(&mut c, y, h, [1.0, 1.0, 1.0, alpha.max(0.16)]);
            if t % MEASURE == 0 {
                let m = env.numbers("", &(t / MEASURE).to_string(), 13.0, "Muted");
                c.push(right(m, g.lanes_x - 10.0, y));
            } else if t % TICKS_PER_BEAT == 0 && beat_h >= 40.0 {
                let b = env.text("", &trim_number(Tick(t).beat()), 10.0, 400, "Muted");
                let mut b = right(b, g.lanes_x - 10.0, y);
                call(&mut b, "diffusealpha", &[0.6]);
                c.push(b);
            }
        }
        let visible = e.notes_near(first, last);
        if skin {
            // Over the skin's notes: a tick at each one's row in its
            // lane's gutter, a line at each tail, what the art cannot
            // say (fake, lift) as a badge.
            for (i, n) in visible {
                let x0 = g.lanes_x + f32::from(n.lane) * g.lane_w;
                let y = y_of(n.tick.0 as f64);
                let color = match n.kind {
                    NoteKind::Mine => [0.95, 0.4, 0.4, 1.0],
                    _ => quant_color(env, n.tick.quantization()),
                };
                let tick_w = (g.lane_w * 0.16).max(4.0);
                c.push(quad_at(
                    &format!("Row.{i}"),
                    [tick_w, 2.0],
                    color,
                    [x0 + tick_w / 2.0, y],
                ));
                if let Some(end) = n.kind.hold_end() {
                    let roll = matches!(n.kind, NoteKind::RollHead { .. });
                    let color = if roll {
                        [0.95, 0.75, 0.25, 0.95]
                    } else {
                        [0.45, 0.85, 0.5, 0.95]
                    };
                    c.push(quad_at(
                        "",
                        [g.lane_w * 0.7, 2.0],
                        color,
                        [x0 + g.lane_w / 2.0, y_of(end.0 as f64)],
                    ));
                }
                let badge = match n.kind {
                    NoteKind::Fake => Some(em::badge_fake()),
                    NoteKind::Lift => Some(em::badge_lift()),
                    _ => None,
                };
                if let Some(b) = badge {
                    let size = (g.lane_w * 0.28).clamp(9.0, 14.0);
                    let mut back = quad("", [size + 4.0, size + 2.0], [0.0, 0.0, 0.0, 0.7]);
                    let at = [x0 + g.lane_w - size / 2.0 - 3.0, y - g.lane_w * 0.3];
                    call(&mut back, "xy", &at);
                    call(&mut back, "cornerradius", &[3.0]);
                    c.push(back);
                    let mut t = env.text("", &b, size, 700, "Text");
                    call(&mut t, "xy", &at);
                    c.push(t);
                }
            }
        } else {
            // Holds' bodies first, then the heads over them.
            let (size, head_h) = g.head();
            let mut heads = Vec::new();
            for (_, n) in visible {
                let x = g.lanes_x + (f32::from(n.lane) + 0.5) * g.lane_w;
                let y = y_of(n.tick.0 as f64);
                if let Some(end) = n.kind.hold_end() {
                    let yt = y_of(end.0 as f64);
                    let y1 = yt.max(y).min(fy + fh + 4.0);
                    let y0 = yt.min(y).max(fy - 4.0);
                    let roll = matches!(n.kind, NoteKind::RollHead { .. });
                    let color = if roll {
                        [0.95, 0.75, 0.25, 0.55]
                    } else {
                        [0.45, 0.85, 0.5, 0.55]
                    };
                    c.push(quad_at(
                        "",
                        [size * 0.55, (y1 - y0).max(1.0)],
                        color,
                        [x, (y0 + y1) / 2.0],
                    ));
                    c.push(quad_at(
                        "",
                        [size * 0.75, 4.0],
                        with_alpha(color, 0.9),
                        [x, yt],
                    ));
                }
                heads.push((x, y, n));
            }
            for (x, y, n) in heads {
                let lane = layout.lanes.get(n.lane as usize);
                let (plate_color, text) = match n.kind {
                    NoteKind::Mine => ([0.25, 0.25, 0.28, 1.0], "✕"),
                    _ => (
                        quant_color(env, n.tick.quantization()),
                        lane.map_or("●", |l| glyph_text(&l.glyph)),
                    ),
                };
                let alpha = if matches!(n.kind, NoteKind::Fake) {
                    0.45
                } else {
                    1.0
                };
                let mut p = quad_at("", [size, head_h], with_alpha(plate_color, alpha), [x, y]);
                call(&mut p, "cornerradius", &[head_h * 0.3]);
                c.push(p);
                let mut glyph = env.text("", text, (head_h * 0.9).min(24.0), 700, "Text");
                call(&mut glyph, "xy", &[x, y]);
                if matches!(n.kind, NoteKind::Mine) {
                    call(&mut glyph, "diffuse", &[1.0, 0.35, 0.35, 1.0]);
                }
                c.push(glyph);
                if matches!(n.kind, NoteKind::Lift) {
                    c.push(quad_at(
                        "",
                        [size, 3.0],
                        [1.0, 1.0, 1.0, 0.9],
                        [x, y - head_h / 2.0 - 2.0],
                    ));
                }
            }
            // Receptors: the lanes' arrows, faint, at the cursor line.
            for (i, l) in layout.lanes.iter().enumerate() {
                let mut r = env.text("", glyph_text(&l.glyph), 14.0, 700, "Muted");
                call(
                    &mut r,
                    "xy",
                    &[
                        g.lanes_x + (i as f32 + 0.5) * g.lane_w,
                        m.line_y - head_h * m.dir(),
                    ],
                );
                call(&mut r, "diffusealpha", &[0.35]);
                c.push(r);
            }
        }
        // The timing's markers at the right of the lanes.
        let mx = g.lanes_x + lanes_w + 10.0;
        let mut on_row: Vec<(i64, usize)> = Vec::new();
        for (tick, seg) in e.segments_in(Tick(first), Tick(last)) {
            let y = y_of(tick.0 as f64);
            if y < fy - 20.0 || y > fy + fh + 20.0 {
                continue;
            }
            let k = match on_row.iter_mut().find(|(t, _)| *t == tick.0) {
                Some((_, k)) => {
                    *k += 1;
                    *k
                }
                None => {
                    on_row.push((tick.0, 0));
                    0
                }
            };
            let color = match seg.kind() {
                SegmentKind::Bpm => "Accent",
                _ => "Muted",
            };
            let mut m = env.text("", &seg.describe(), 12.0, 600, color);
            crate::look::ellipsized(&mut m, fx + fw - mx - 4.0);
            c.push(left(m, mx, y + k as f32 * 14.0));
        }
        self.audio_marks(&m, timing, &mut c);
        c.extend(self.record_layer(&m, timing));
        // The cursor line, and the row it is on.
        let cursor_y = y_of(e.cursor().0 as f64);
        self.audio_line_at(&mut c, cursor_y, 2.0, with_alpha(env.color("Accent"), 0.95));
        let mut line = quad(
            "Cursor",
            [lanes_w + 16.0, 3.0],
            with_alpha(env.color("Accent"), 0.95),
        );
        call(
            &mut line,
            "xy",
            &[g.lanes_x + lanes_w / 2.0, y_of(e.cursor().0 as f64)],
        );
        c.push(line);
        if !self.recording() {
            let lane = self.controller_lane.min(lanes.saturating_sub(1) as u8);
            let mut cell = quad(
                "ControllerLane",
                [g.lane_w - 4.0, 12.0],
                with_alpha(env.color("Accent"), 0.35),
            );
            call(
                &mut cell,
                "xy",
                &[g.lanes_x + (f32::from(lane) + 0.5) * g.lane_w, cursor_y],
            );
            c.push(cell);
            if let Some((lane, tick)) = self.controller_anchor {
                let mut head = quad(
                    "ControllerAnchor",
                    [g.lane_w - 4.0, 6.0],
                    env.color("Accent"),
                );
                call(
                    &mut head,
                    "xy",
                    &[
                        g.lanes_x + (f32::from(lane) + 0.5) * g.lane_w,
                        y_of(tick.0 as f64),
                    ],
                );
                c.push(head);
            }
        }
        let mut f = frame("FieldLayer", c);
        f.clip = Some([fx, fy, fx + fw, fy + fh]);
        f
    }

    /// The panel: where the cursor is and what is there, and buttons.
    fn panel(&self) -> Actor {
        let g = self.geo;
        let env = &self.env;
        let e = self.editor.borrow();
        let [px, py, pw, ph] = g.panel;
        let mut c = Vec::new();
        let mut plate = env.component(
            "Editor.Panel",
            "Panel",
            &Spec::new([pw, ph], ""),
            "PanelPlate",
            [px, py],
        );
        plate.name = "PanelPlate".into();
        c.push(plate);
        let song = e.song();
        let chart = e.chart();
        let layout = e.layout();
        let small = g.compact;
        let size = if small { 12.0 } else { 14.0 };
        let line_h = if small { 16.0 } else { 20.0 };
        let mut y = py + if small { 16.0 } else { 24.0 };
        let x = px + 16.0;
        let width = pw - 32.0;
        // A line at `x`, `w` wide (wrapped past it).
        let line = |name: &str, s: &str, weight: u16, color: &str, x: f32, w: f32, y: f32| {
            let mut t = env.text(name, s, size, weight, color);
            crate::look::ellipsized(&mut t, w);
            left(t, x, y)
        };
        let mut push = |c: &mut Vec<Actor>, name: &str, s: &str, weight: u16, color: &str| {
            c.push(line(name, s, weight, color, x, width, y));
            y += line_h;
        };
        let artist = if song.artist.is_empty() {
            UiText::data("—")
        } else {
            UiText::data(&song.artist)
        };
        push(&mut c, "Panel.Artist", &artist, 400, "Muted");
        // The chart's style, then its difficulty and level as the file
        // has them (and its place among the song's charts).
        let chart_line = format!(
            "{} · {}",
            super::data::style_name(&layout.id, &layout.name),
            UiText::data(format!(
                "{} {} ({}/{})",
                chart.difficulty.name(),
                chart.meter,
                e.chart_index() + 1,
                song.charts.len()
            ))
        );
        push(&mut c, "Panel.Chart", &chart_line, 700, "Text");
        let cursor = e.cursor();
        let measure = cursor.0.div_euclid(MEASURE);
        push(
            &mut c,
            "Panel.Beat",
            &em::panel_beat(
                trim_number(cursor.beat()),
                measure.to_string(),
                clock(e.cursor_seconds()),
            ),
            400,
            "Text",
        );
        // The snap, then the note tool: a list of two.
        push(
            &mut c,
            "Panel.Snap",
            &format!("{} · {}", em::panel_snap(e.snap()), e.tool().label()),
            400,
            "Text",
        );
        push(&mut c, "Button.View", &self.view_line(), 400, "Accent");
        if let Some(line) = self.audio_line().filter(|_| !small) {
            push(&mut c, "Button.Audio", &line, 400, "Accent");
        }
        let bpm = trim_number(e.timing().bpm_at_beat(cursor.beat()));
        let bpm = if e.has_own_timing() {
            em::panel_bpm_own(bpm)
        } else {
            em::panel_bpm(bpm)
        };
        push(&mut c, "Panel.Bpm", &bpm, 400, "Text");
        for (name, text, color) in self.sound_lines() {
            push(&mut c, name, &text, 400, color);
        }
        drop(push);
        let at = e.segments_at(cursor);
        if !at.is_empty() {
            // "Here:", then the changes at the cursor as a list.
            let label = em::panel_here();
            let lw = crate::look::mono_width(&label, size) + size * 0.5;
            c.push(line("Panel.HereLabel", &label, 400, "Accent", x, lw, y));
            let s: Vec<String> = at.iter().map(|s| s.describe().into()).collect();
            c.push(line(
                "Panel.Here",
                &s.join(" · "),
                400,
                "Accent",
                x + lw,
                (width - lw).max(size),
                y,
            ));
            y += line_h;
        }
        let mut push = |c: &mut Vec<Actor>, name: &str, s: &str, weight: u16, color: &str| {
            c.push(line(name, s, weight, color, x, width, y));
            y += line_h;
        };
        push(
            &mut c,
            "Panel.Notes",
            &em::panel_notes(e.note_count()),
            400,
            "Muted",
        );
        if let Some((a, b)) = e.selection() {
            push(
                &mut c,
                "Panel.Selection",
                &em::panel_selection(trim_number(a.beat()), trim_number(b.beat())),
                400,
                "Accent",
            );
        }
        let saved = if e.is_dirty() {
            em::panel_unsaved()
        } else {
            em::panel_saved()
        };
        push(
            &mut c,
            "Panel.Saved",
            &saved,
            600,
            if e.is_dirty() { "Accent" } else { "Muted" },
        );
        if !self.status.is_empty() {
            push(&mut c, "Panel.Status", &self.status, 400, "Muted");
        }
        // Buttons along the panel's bottom.
        let mut buttons = vec![("Button.Menu", em::panel_menu())];
        if self.place.save.is_some() {
            buttons.push(("Button.Save", common::save()));
        }
        buttons.push(("Button.Play", em::panel_play()));
        let n = buttons.len() as f32;
        let bh = if small { 34.0 } else { 40.0 };
        let bw = (pw - 32.0 - (n - 1.0) * 8.0) / n;
        let by = py + ph - 12.0 - bh / 2.0;
        for (i, (name, label)) in buttons.iter().enumerate() {
            c.push(env.component(
                "Button",
                "Button",
                &Spec::new([bw, bh], label.as_str()),
                name,
                [px + 16.0 + bw / 2.0 + i as f32 * (bw + 8.0), by],
            ));
        }
        frame("Panel", c)
    }

    /// The panel's line saying how the field is drawn (a tap changes
    /// the view).
    fn view_line(&self) -> String {
        let mut s: String = match self.view {
            FieldView::Edit => em::view_edit(),
            FieldView::Play => {
                let scroll = self.skin.map(|s| s.scroll).unwrap_or_default();
                // The player's speed as the options write it.
                let speed = match scroll.speed {
                    ddi_engine::scroll::SpeedMod::XMod(x) => format!("{}x", trim_number(x)),
                    ddi_engine::scroll::SpeedMod::CMod(b) => format!("C{}", trim_number(b)),
                };
                if scroll.reverse {
                    em::view_play_reverse(speed)
                } else {
                    em::view_play(speed)
                }
            }
        }
        .into();
        if self.plates && self.skin.is_some() {
            // A list: "Play view · 2x · compact".
            s = format!("{s} · {}", em::view_compact());
        }
        if !self.geo.compact {
            // Its key, as its cap says it: a key's name, no one's words.
            let key = crate::keycaps::KeyboardKey::Character('v').label();
            s = format!("{s} ({})", ddi_l10n::UiText::data(key));
        }
        s
    }

    /// Draws the field and the panel again when something changed; the
    /// field alone when only it moved (a glide, the music heard).
    fn refresh(&mut self, root: &mut Actor, cx: &mut Cx) {
        if let Some((shown, version)) = self.drawn
            && version == self.version
        {
            if shown == self.shown {
                return;
            }
            if self.geometry(cx) == self.geo {
                self.attach_texture(cx);
                if let Some(old) = hit::find_mut(root, "FieldLayer") {
                    *old = self.field();
                }
                if let Some(old) = hit::find_mut(root, "OverviewMarks") {
                    *old = self.overview_marks();
                }
                self.drawn = Some((self.shown, self.version));
                self.send_picture();
                if let Some(view) = &mut self.env.state.borrow_mut().editor {
                    view.shown = self.shown;
                }
                return;
            }
        }
        let geo = self.geometry(cx);
        if geo != self.geo {
            *root = self.tree(cx);
            root.finish_tweening();
        } else {
            self.attach_texture(cx);
            let mut parts = vec![
                ("FieldLayer", self.field()),
                ("OverviewMarks", self.overview_marks()),
                ("Panel", self.panel()),
            ];
            let strip = self.strip_key();
            if self.strip_for != Some(strip) {
                self.strip_for = Some(strip);
                parts.push(("Overview", self.overview_strip()));
            }
            let key = self.footer_key();
            if self.footer_for != Some(key) {
                self.footer_for = Some(key);
                parts.push(("Footer", self.footer(cx)));
            }
            for (name, a) in parts {
                if let Some(old) = hit::find_mut(root, name) {
                    *old = a;
                }
            }
            self.drawn = Some((self.shown, self.version));
            self.send_picture();
        }
        self.publish();
    }

    /// The editor leaves: the debug view no longer shows it, the shell
    /// draws no field.
    fn gone(&mut self) {
        self.env.state.borrow_mut().editor = None;
        self.left = true;
        if self.pictured.take().is_some()
            && let Some(h) = &self.host
        {
            h.show_field(None, &self.editor.borrow());
        }
        self.send_audio();
    }

    fn publish(&self) {
        let e = self.editor.borrow();
        let mut st = self.env.state.borrow_mut();
        st.screen = "editor".into();
        st.compact = self.geo.compact;
        st.song = e.song().title.clone();
        st.status = self.status.clone();
        st.editor = Some(EditorView {
            song: e.song().title.clone(),
            chart: e.chart_index(),
            charts: e.song().charts.len(),
            layout: e.chart().layout.clone(),
            cursor: e.cursor().0,
            snap: e.snap(),
            tool: e.tool().name().into(),
            notes: e.note_count(),
            selection: e.selection().map(|(a, b)| (a.0, b.0)),
            dirty: e.is_dirty(),
            listening: self.listening,
            can_undo: e.can_undo(),
            can_redo: e.can_redo(),
            segments: e
                .segments_at(e.cursor())
                .iter()
                .map(|s| s.describe().into())
                .collect(),
            shown: self.shown,
            view: self.view.name().into(),
            plates: !self.skin_drawn(),
            beat_h: self.mapping(e.timing()).beat_height(e.timing()),
            metronome: e.sounds().metronome,
            clap: e.sounds().clap,
            taps: self.sound.taps.len(),
            tapped: self.sound.taps.estimate().map(|t| t.bpm),
            overview: self.overview().map_or(0, |o| o.levels.len()),
            audio: self.audio_debug(),
            record: self.record_view(),
        });
    }

    // ---------------------------------------------------------------------
    // Actions.
    // ---------------------------------------------------------------------

    /// Runs `f` on the editor; the song is drawn again.
    fn edit(&mut self, f: impl FnOnce(&mut Editor)) {
        f(&mut self.editor.borrow_mut());
        self.changed();
    }

    fn listen(&mut self, cx: &mut Cx) {
        self.controller_anchor = None;
        if self.listening {
            self.stop_listening(cx);
        } else {
            let from = self.editor.borrow().cursor_seconds();
            self.listening = true;
            // The cursor's own row passes too.
            self.passed_to = Some(self.editor.borrow().cursor().0 as f64 - 0.5);
            self.listen_started();
            self.call(EditorCall::Listen { from }, cx);
            self.say(em::status_listening());
        }
    }

    /// Stops the music; the cursor goes to the snapped row last heard.
    fn stop_listening(&mut self, cx: &mut Cx) {
        if !self.listening {
            return;
        }
        let heard = self.heard;
        self.listening = false;
        (self.heard, self.passed_to) = (None, None);
        self.events.clear();
        self.call(EditorCall::Stop, cx);
        if self.end_record(heard) {
            return;
        }
        let tick = Tick(self.shown.round() as i64);
        self.edit(|e| {
            let t = e.snap_tick(tick);
            e.set_cursor(t, false);
        });
        self.say("");
    }

    /// While listening in the skin: its events of the notes the music
    /// passed since the last frame (the last few kept).
    fn pass_notes(&mut self, seconds: f64) {
        if !self.skin_drawn() || self.recording() {
            return;
        }
        let from = self.passed_to.unwrap_or(self.shown);
        let mut passed = editor_field::passed(
            &self.editor.borrow(),
            from,
            self.shown,
            seconds,
            &mut self.seq,
        );
        self.events.append(&mut passed);
        self.keep_events();
        self.passed_to = Some(self.shown.max(from));
    }

    /// The last few of the skin's events.
    fn keep_events(&mut self) {
        let keep = 64;
        if self.events.len() > keep {
            self.events.drain(..self.events.len() - keep);
        }
    }

    fn playtest(&mut self, from_cursor: bool, auto: bool, cx: &mut Cx) {
        self.stop_listening(cx);
        self.call(EditorCall::Playtest { from_cursor, auto }, cx);
    }

    fn save(&mut self, cx: &mut Cx) {
        self.save_then(None, cx);
    }

    /// Saves; `after`: the editor is left once it ends well
    /// ([`EditorScreen::after_save`]).
    fn save_then(&mut self, after: Option<bool>, cx: &mut Cx) {
        self.after_save = after;
        if self.place.save.is_none() {
            self.say(em::status_cannot_save());
            return;
        }
        let editor = self.editor.clone();
        let host = self.host.clone();
        let save = Rc::new(move |cx: &mut Cx| {
            let e = editor.borrow();
            if let Some(h) = &host {
                h.call(
                    EditorCall::Save {
                        revision: e.revision(),
                    },
                    &e,
                    cx,
                );
            }
        });
        // Charts read with what the editor does not keep (a routine
        // chart's second player, attacks on notes), edited since: saving
        // writes them without it. Said first, with a copy offered in the
        // file's place; charts not edited go back as they came.
        let losses = ddi_chart::formats::sm_write::note_losses(self.editor.borrow().song());
        if !losses.is_empty() {
            let list = losses
                .iter()
                .map(|l| (l.chart + 1).to_string())
                .collect::<Vec<_>>()
                .join(", ");
            let copy = Rc::new(|cx: &mut Cx| {
                cx.broadcast(Message::new(ACTION).with("Action", Param::Str("export".into())));
            });
            self.after_save = None;
            cx.overlay(
                ConfirmDialog::new(
                    self.env.clone(),
                    &em::save_loss_title(),
                    &em::save_loss_body(losses.len(), list),
                    &em::save_loss_anyway(),
                    save,
                )
                .with_answer(&em::save_loss_copy(), copy),
                true,
            );
            return;
        }
        match &self.place.confirm {
            Some(file) => {
                let name = file.rsplit(['/', '\\']).next().unwrap_or(file);
                cx.overlay(
                    ConfirmDialog::new(
                        self.env.clone(),
                        &em::save_over_title(),
                        &em::save_over_body(self.env.platform.l10n(), file, name),
                        &common::save(),
                        save,
                    ),
                    true,
                )
            }
            None => save(cx),
        }
    }

    fn back(&mut self, cx: &mut Cx) {
        self.leave(false, cx);
    }

    /// The editor is to be left: by Back (`quit` false: a key, the
    /// header's, the menu's, the browser's, which the guard's history
    /// entry turns into this) or because the window is to close (`quit`:
    /// the game quits after, [`crate::ui::CLOSE_REQUESTED`]). With
    /// unsaved changes it asks first: Stay, Save (where the song can be
    /// saved: saved, then left) or Discard (left as it was last saved,
    /// its autosave forgotten).
    fn leave(&mut self, quit: bool, cx: &mut Cx) {
        self.stop_listening(cx);
        if !self.editor.borrow().is_dirty() {
            self.call(EditorCall::Leave, cx);
            self.left_now(quit, cx);
            return;
        }
        let host = self.host.clone();
        let editor = self.editor.clone();
        let by = if quit { "quit" } else { "back" };
        let discard = Rc::new(move |cx: &mut Cx| {
            if let Some(h) = &host {
                h.call(EditorCall::Leave, &editor.borrow(), cx);
            }
            cx.broadcast(Message::new(LEAVE).with("Action", Param::Str(by.into())));
        });
        let body = if self.place.new_song {
            em::leave_new_song_body(self.env.platform.l10n())
        } else {
            em::leave_body()
        };
        let mut question = ConfirmDialog::new(
            self.env.clone(),
            &em::leave_title(),
            &body,
            &em::leave_discard(),
            discard,
        )
        .with_no(&em::leave_stay())
        .named(crate::ui::LEAVE_QUESTION);
        if self.place.save.is_some() {
            let save = Rc::new(move |cx: &mut Cx| {
                cx.broadcast(Message::new(LEAVE_SAVE).with("Action", Param::Str(by.into())));
            });
            question = question.with_answer(&common::save(), save);
        }
        cx.overlay(question, true);
    }

    /// The editor goes (clean, or its changes discarded or saved).
    fn left_now(&mut self, quit: bool, cx: &mut Cx) {
        self.gone();
        if quit {
            cx.request(crate::UiRequest::Quit);
        } else {
            cx.close(true);
        }
    }

    fn open_menu(&mut self, cx: &mut Cx) {
        let e = self.editor.borrow();
        let mut items: Vec<(&str, String)> = vec![(
            "listen",
            if self.listening {
                em::menu_stop()
            } else {
                em::menu_listen()
            }
            .into(),
        )];
        items.push(("play", em::menu_play_cursor().into()));
        items.push(("play-start", em::menu_play_start().into()));
        items.push(("auto", em::menu_autoplay_cursor().into()));
        drop(e);
        self.record_items(&mut items);
        self.sound_items(&mut items);
        let e = self.editor.borrow();
        items.push(("undo", em::menu_undo().into()));
        items.push(("redo", em::menu_redo().into()));
        items.push(("tool", em::menu_tool(e.tool().key()).into()));
        items.push(("timing", em::menu_timing().into()));
        items.push(("song", em::menu_song().into()));
        items.push(("chart", em::menu_chart().into()));
        if e.selection().is_some() {
            items.push(("copy", common::copy().into()));
            items.push(("cut", em::menu_cut().into()));
            items.push(("delete", em::menu_delete_selection().into()));
            items.push(("mirror", em::menu_mirror_selection().into()));
        } else {
            items.push(("select-all", em::menu_select_all().into()));
        }
        if e.clip().is_some() {
            items.push(("paste", em::menu_paste().into()));
        }
        if self.place.save.is_some() {
            items.push(("save", common::save().into()));
        }
        let platform = self.env.platform.l10n();
        items.push(("export", em::menu_export(platform, ".ssc").into()));
        if ddi_chart::formats::sm_write::sm_losses(e.song()).is_empty() {
            items.push(("export-sm", em::menu_export(platform, ".sm").into()));
        }
        items.push((
            "view",
            match self.view {
                FieldView::Edit => em::menu_view_play(),
                FieldView::Play => em::menu_view_edit(),
            }
            .into(),
        ));
        self.audio_items(&mut items);
        if self.skin.is_some() {
            items.push((
                "plates",
                if self.plates {
                    em::menu_field_skin()
                } else {
                    em::menu_field_compact()
                }
                .into(),
            ));
        }
        items.extend(
            [
                ("place", em::menu_place()),
                ("lane-prev", em::menu_lane_previous()),
                ("lane-next", em::menu_lane_next()),
                ("range-start", em::menu_range_start()),
                ("range-end", em::menu_range_end()),
                ("range-clear", em::menu_range_clear()),
                ("nudge-back", em::menu_nudge_earlier()),
                ("nudge-forward", em::menu_nudge_later()),
                ("jump-start", em::menu_jump_start()),
                ("jump-end", em::menu_jump_end()),
                ("measure-back", em::menu_measure_previous()),
                ("measure-forward", em::menu_measure_next()),
                ("zoom-in", em::menu_zoom_in()),
                ("zoom-out", em::menu_zoom_out()),
                ("tap-tempo", em::menu_tap_tempo()),
            ]
            .map(|(id, label)| (id, label.into())),
        );
        items.push(("leave", em::menu_leave().into()));
        drop(e);
        let items = items
            .into_iter()
            .map(|(id, l)| (id.to_string(), l))
            .collect();
        cx.overlay(
            ActionsDialog::new(self.env.clone(), &em::menu_title(), items, pick(ACTION)),
            true,
        );
    }

    /// What the menu's action `id` does.
    fn action(&mut self, id: &str, cx: &mut Cx) {
        cx.focus("FieldLayer");
        if let Some(i) = id
            .strip_prefix("tool:")
            .and_then(|s| s.parse::<usize>().ok())
        {
            if let Some(tool) = NoteTool::ALL.get(i) {
                self.controller_anchor = None;
                self.edit(|e| e.set_tool(*tool));
            }
            return;
        }
        if id.starts_with("record") {
            self.controller_anchor = None;
        }
        if self.record_action(id, cx) {
            return;
        }
        if self.sound_action(id) || self.audio_action(id) {
            return;
        }
        match id {
            "place" => self.controller_place(),
            "lane-prev" => self.controller_lane(-1),
            "lane-next" => self.controller_lane(1),
            "range-start" => {
                self.range_anchor = Some(self.editor.borrow().cursor());
                self.say(em::status_range_start());
            }
            "range-end" => {
                if let Some(from) = self.range_anchor.take() {
                    self.edit(|e| e.select(from, e.cursor()));
                }
            }
            "range-clear" => {
                self.range_anchor = None;
                self.edit(Editor::clear_selection);
            }
            "nudge-back" => self.edit(|e| e.shift_selection(-1)),
            "nudge-forward" => self.edit(|e| e.shift_selection(1)),
            "jump-start" => self.edit(|e| e.set_cursor(Tick::ZERO, false)),
            "jump-end" => self.edit(|e| e.set_cursor(e.end(), false)),
            "measure-back" => self.edit(|e| e.move_measures(-1, false)),
            "measure-forward" => self.edit(|e| e.move_measures(1, false)),
            "zoom-in" => self.zoom(1),
            "zoom-out" => self.zoom(-1),
            "tap-tempo" => self.open_tap(cx),
            "listen" => self.listen(cx),
            "play" => self.playtest(true, false, cx),
            "play-start" => self.playtest(false, false, cx),
            "auto" => self.playtest(true, true, cx),
            "undo" => self.edit(Editor::undo),
            "redo" => self.edit(Editor::redo),
            "tool" => cx.overlay(
                ActionsDialog::new(
                    self.env.clone(),
                    &em::tool_title(),
                    NoteTool::ALL
                        .iter()
                        .enumerate()
                        .map(|(i, t)| (format!("tool:{i}"), t.label().into()))
                        .collect(),
                    pick(ACTION),
                ),
                true,
            ),
            "timing" => self.open_timing(cx),
            "song" => self.open_song(cx),
            "chart" => self.open_chart(cx),
            "copy" => self.edit(Editor::copy),
            "cut" => self.edit(Editor::cut),
            "paste" => self.edit(Editor::paste),
            "delete" => self.edit(Editor::delete_selection),
            "mirror" => self.edit(|e| e.turn_selection(Turn::Mirror)),
            "select-all" => self.edit(Editor::select_all),
            "save" => self.save(cx),
            "export" => self.call(EditorCall::Export { sm: false }, cx),
            "export-sm" => self.call(EditorCall::Export { sm: true }, cx),
            "leave" => self.back(cx),
            "view" => self.toggle_view(),
            "plates" => self.toggle_plates(),
            _ => {}
        }
    }

    /// The beat's height halved or doubled `by` times.
    fn zoom(&mut self, by: i32) {
        self.zoom_steps = (self.zoom_steps + by).clamp(-3, 3);
        self.changed();
    }

    /// The edit view (rows by beat) or the play view (as play has them).
    fn toggle_view(&mut self) {
        self.view = match self.view {
            FieldView::Edit => FieldView::Play,
            FieldView::Play => FieldView::Edit,
        };
        self.say(match self.view {
            FieldView::Edit => em::status_view_edit(),
            FieldView::Play => em::status_view_play(),
        });
    }

    /// The notes on plates (the compact field) or in the skin.
    fn toggle_plates(&mut self) {
        if self.skin.is_none() {
            return;
        }
        self.plates = !self.plates;
        self.say(if self.plates {
            em::status_field_compact()
        } else {
            em::status_field_skin()
        });
    }

    fn controller_lane(&mut self, by: i32) {
        self.controller_lane = (i32::from(self.controller_lane) + by)
            .clamp(0, i32::from(self.editor.borrow().lanes().saturating_sub(1)))
            as u8;
        self.say(em::status_lane(self.controller_lane + 1));
    }

    fn controller_place(&mut self) {
        if let Some((lane, from)) = self.controller_anchor.take() {
            self.edit(|e| e.place_long(lane, from, e.cursor()));
            self.say(em::status_long_placed());
            return;
        }
        let lane = self
            .controller_lane
            .min(self.editor.borrow().lanes().saturating_sub(1));
        let e = self.editor.borrow();
        let tick = e.cursor();
        let long = matches!(e.tool(), NoteTool::Hold | NoteTool::Roll);
        // Removal is immediate, including a cursor within an existing hold.
        let covered = e.note_at(lane, tick).is_some();
        drop(e);
        if long && !covered {
            self.controller_anchor = Some((lane, tick));
            self.say(em::status_head_set());
        } else {
            self.edit(|e| {
                e.toggle_at(lane, tick);
            });
        }
    }

    fn next_tool(&mut self, by: i32) {
        self.controller_anchor = None;
        let tools = NoteTool::ALL;
        let at = tools
            .iter()
            .position(|t| *t == self.editor.borrow().tool())
            .unwrap_or(0) as i32;
        let next = tools[(at + by).rem_euclid(tools.len() as i32) as usize];
        self.edit(|e| e.set_tool(next));
        self.say(em::status_tool(next.key()));
    }

    /// A validated value; numeric callers provide controller controls too.
    fn value_dialog(
        &self,
        title: &str,
        note: &str,
        value: &str,
        apply: impl Fn(&mut Editor, &str) -> Result<(), String> + 'static,
    ) -> ValueDialog {
        let editor = self.editor.clone();
        let submit: SubmitFn = Rc::new(move |text: &str, cx: &mut Cx| {
            apply(&mut editor.borrow_mut(), text.trim())?;
            cx.broadcast(Message::new(CHANGED));
            Ok(())
        });
        ValueDialog::new(self.env.clone(), title, note, value, submit)
    }

    /// The timing at the cursor: each kind of segment, the offset, and
    /// how timing changes treat the notes.
    fn open_timing(&mut self, cx: &mut Cx) {
        let e = self.editor.borrow();
        let tick = e.cursor();
        let at = e.segments_at(tick);
        let mut items = Vec::new();
        for kind in SegmentKind::ALL {
            let here = at.iter().find(|s| s.kind() == kind);
            let label = match (kind, here) {
                (_, Some(s)) => em::timing_item(kind.key(), segment_text(s)),
                (SegmentKind::Bpm, None) => {
                    em::timing_bpm_before(trim_number(e.timing().bpm_at_beat(tick.beat())))
                }
                _ => em::timing_item(kind.key(), "—"),
            };
            items.push((format!("seg:{}", kind.key()), label.into()));
        }
        items.push((
            "offset".into(),
            em::timing_offset(trim_number(e.timing().offset_seconds)).into(),
        ));
        items.push((
            "retime".into(),
            match self.retime.get() {
                Retime::KeepBeats => em::timing_keep_beats(),
                Retime::KeepTimes => em::timing_keep_times(),
            }
            .into(),
        ));
        items.push((
            "own".into(),
            if e.has_own_timing() {
                em::timing_own_on()
            } else {
                em::timing_own_off()
            }
            .into(),
        ));
        let note = em::timing_note(trim_number(tick.beat()));
        drop(e);
        cx.overlay(
            ActionsDialog::new(self.env.clone(), &em::timing_title(), items, pick(TIMING))
                .with_note(&note),
            true,
        );
    }

    fn timing_action(&mut self, id: &str, cx: &mut Cx) {
        let retime = self.retime.clone();
        match id {
            "offset" => {
                let value = trim_number(self.editor.borrow().timing().offset_seconds);
                let dialog = self.value_dialog(
                    &em::offset_title(),
                    &em::offset_note(),
                    &value,
                    move |e, t| {
                        let v = parse_number(t)?;
                        e.set_offset(v, retime.get());
                        Ok(())
                    },
                );
                cx.overlay(
                    dialog.numbers(Numbers::scalar(
                        value.parse().unwrap_or(0.0),
                        0.001,
                        -1e6,
                        1e6,
                    )),
                    true,
                );
            }
            "retime" => {
                self.retime.set(match self.retime.get() {
                    Retime::KeepBeats => Retime::KeepTimes,
                    Retime::KeepTimes => Retime::KeepBeats,
                });
                self.open_timing(cx);
            }
            "own" => {
                self.edit(|e| {
                    let own = e.has_own_timing();
                    e.set_own_timing(!own);
                });
                self.open_timing(cx);
            }
            other => {
                let Some(kind) = other
                    .strip_prefix("seg:")
                    .and_then(|k| SegmentKind::ALL.into_iter().find(|s| s.key() == k))
                else {
                    return;
                };
                self.ask_segment(kind, cx);
            }
        }
    }

    fn ask_segment(&mut self, kind: SegmentKind, cx: &mut Cx) {
        let (tick, current) = {
            let e = self.editor.borrow();
            let tick = e.cursor();
            let here = e.segments_at(tick).into_iter().find(|s| s.kind() == kind);
            (tick, here)
        };
        let value = current.as_ref().map(segment_text).unwrap_or_default();
        let note = match kind {
            SegmentKind::Bpm => em::segment_note_bpm(),
            SegmentKind::Stop | SegmentKind::Delay => em::segment_note_stop(),
            SegmentKind::Warp | SegmentKind::Fake => em::segment_note_length(),
            SegmentKind::Speed => em::segment_note_speed(),
            SegmentKind::Scroll => em::segment_note_scroll(),
            SegmentKind::TimeSignature => em::segment_note_time_signature(),
            SegmentKind::TickCount => em::segment_note_tick_count(),
            SegmentKind::Combo => em::segment_note_combo(),
            SegmentKind::Label => em::segment_note_label(),
        };
        let retime = self.retime.clone();
        let dialog = self.value_dialog(
            &em::segment_title(kind.key(), trim_number(tick.beat())),
            &note,
            &value,
            move |e, t| {
                if t.is_empty() {
                    e.remove_segment(kind, tick, retime.get());
                    return Ok(());
                }
                let segment = parse_segment(kind, t)?;
                if e.set_segment(tick, segment, retime.get()) {
                    Ok(())
                } else {
                    Err(em::error_not_kept().into())
                }
            },
        );
        if kind == SegmentKind::Label {
            cx.overlay(dialog, true);
            return;
        }
        let scalar = |fallback, step, min, max| {
            Numbers::scalar(value.parse().unwrap_or(fallback), step, min, max)
        };
        let mut numbers = match kind {
            SegmentKind::Bpm => scalar(
                self.editor.borrow().timing().bpm_at_beat(tick.beat()),
                0.01,
                0.01,
                1e6,
            ),
            SegmentKind::Stop | SegmentKind::Delay => scalar(0.0, 0.001, -1e6, 1e6),
            SegmentKind::Warp | SegmentKind::Fake => scalar(1.0, 1.0 / 48.0, 0.0, 1e6),
            SegmentKind::Scroll => scalar(1.0, 0.01, -1e6, 1e6),
            SegmentKind::TickCount => scalar(4.0, 1.0, 0.0, 48.0),
            SegmentKind::Speed => {
                let parts: Vec<_> = value.split_whitespace().collect();
                let value = |i, fallback| {
                    parts
                        .get(i)
                        .and_then(|v: &&str| v.parse().ok())
                        .unwrap_or(fallback)
                };
                Numbers {
                    fields: vec![
                        Number::new(|v| em::number_ratio(v), value(0, 1.0), 0.01, -1e6, 1e6),
                        Number::new(|v| em::number_duration(v), value(1, 0.0), 0.01, 0.0, 1e6),
                    ],
                    format: NumberFormat::Speed,
                    choice: usize::from(parts.get(2) == Some(&"s")),
                    remove: true,
                }
            }
            SegmentKind::TimeSignature | SegmentKind::Combo => {
                let default = if kind == SegmentKind::TimeSignature {
                    4.0
                } else {
                    1.0
                };
                let parts: Vec<_> = value.split('/').collect();
                let value = |i| {
                    parts
                        .get(i)
                        .and_then(|v: &&str| v.parse().ok())
                        .unwrap_or(default)
                };
                let labels: [super::numbers::Label; 2] = if kind == SegmentKind::TimeSignature {
                    [|v| em::number_numerator(v), |v| em::number_denominator(v)]
                } else {
                    [|v| em::number_hit(v), |v| em::number_miss(v)]
                };
                let min = if kind == SegmentKind::TimeSignature {
                    1.0
                } else {
                    0.0
                };
                Numbers {
                    fields: (0..2)
                        .map(|i| Number::new(labels[i], value(i), 1.0, min, u32::MAX as f64))
                        .collect(),
                    format: NumberFormat::Pair("/"),
                    choice: 0,
                    remove: true,
                }
            }
            SegmentKind::Label => unreachable!(),
        };
        numbers.remove = true;
        cx.overlay(dialog.numbers(numbers), true);
    }

    /// The song's fields.
    fn open_song(&mut self, cx: &mut Cx) {
        let mut info = self.editor.borrow().song_info();
        let items = SONG_FIELDS
            .iter()
            .map(|(id, field)| (id.to_string(), field.line(id, &mut info).into()))
            .collect();
        cx.overlay(
            ActionsDialog::new(self.env.clone(), &em::song_title(), items, pick(SONG)),
            true,
        );
    }

    fn song_action(&mut self, id: &str, cx: &mut Cx) {
        let Some(&(id, field)) = SONG_FIELDS.iter().find(|(f, _)| *f == id) else {
            return;
        };
        let value = field.value(&mut self.editor.borrow().song_info());
        let title = em::song_field(id);
        let dialog = self.value_dialog(&title, &field.note(), &value, move |e, t| {
            let mut info = e.song_info();
            field.set(&mut info, t)?;
            e.set_song_info(info);
            Ok(())
        });
        match field {
            SongField::Seconds(_) => cx.overlay(
                dialog.numbers(Numbers::scalar(
                    value.parse().unwrap_or(0.0),
                    0.001,
                    0.0,
                    1e6,
                )),
                true,
            ),
            SongField::DisplayBpm => {
                let (a, b, choice) = match self.editor.borrow().song_info().display_bpm {
                    DisplayBpm::Actual => (120.0, 120.0, 0),
                    DisplayBpm::Random => (120.0, 120.0, 1),
                    DisplayBpm::Single(a) => (a, a, 2),
                    DisplayBpm::Range(a, b) => (a, b, 3),
                };
                cx.overlay(
                    dialog.numbers(Numbers {
                        fields: vec![
                            Number::new(|v| em::number_bpm(v), a, 0.01, 0.01, 1e6),
                            Number::new(|v| em::number_upper_bpm(v), b, 0.01, 0.01, 1e6),
                        ],
                        format: NumberFormat::DisplayBpm,
                        choice,
                        remove: false,
                    }),
                    true,
                );
            }
            _ => cx.overlay(dialog, true),
        }
    }

    /// The chart's fields, and the song's other charts.
    fn open_chart(&mut self, cx: &mut Cx) {
        let e = self.editor.borrow();
        let info = e.chart_info();
        let mut items: Vec<(String, String)> = vec![
            (
                "difficulty".into(),
                em::chart_difficulty(info.difficulty.name()).into(),
            ),
            (
                "meter".into(),
                em::chart_meter(info.meter.to_string()).into(),
            ),
            ("name".into(), em::chart_name(&info.name).into()),
            (
                "description".into(),
                em::chart_description(&info.description).into(),
            ),
            ("credit".into(), em::chart_credit(&info.credit).into()),
        ];
        let n = e.song().charts.len();
        if n > 1 {
            items.push(("prev".into(), em::chart_previous().into()));
            items.push(("next".into(), em::chart_next().into()));
        }
        items.push(("add".into(), em::chart_add().into()));
        if n > 1 {
            items.push(("remove".into(), em::chart_remove().into()));
        }
        let title = em::chart_title(e.chart_index() + 1, n);
        drop(e);
        cx.overlay(
            ActionsDialog::new(self.env.clone(), &title, items, pick(CHART)),
            true,
        );
    }

    fn chart_action(&mut self, id: &str, cx: &mut Cx) {
        self.controller_anchor = None;
        self.range_anchor = None;
        let info = self.editor.borrow().chart_info();
        let count = self.editor.borrow().song().charts.len();
        let index = self.editor.borrow().chart_index();
        match id {
            "difficulty" => {
                let all = ddi_chart::Difficulty::ALL;
                let at = all.iter().position(|d| *d == info.difficulty).unwrap_or(0);
                let next = all[(at + 1) % all.len()];
                self.edit(|e| {
                    e.set_chart_info(ChartInfo {
                        difficulty: next,
                        ..info
                    })
                });
                self.open_chart(cx);
            }
            "prev" => {
                self.edit(|e| e.select_chart((index + count - 1) % count));
            }
            "next" => {
                self.edit(|e| e.select_chart((index + 1) % count));
            }
            "add" => {
                let items = ddi_chart::BUILTIN_LAYOUTS
                    .iter()
                    .filter_map(|id| ddi_chart::Layout::builtin(id))
                    .map(|l| {
                        // The style, then its lanes: a list of two.
                        (
                            format!("add:{}", l.id),
                            format!(
                                "{} · {}",
                                super::data::style_name(&l.id, &l.name),
                                em::chart_lanes(l.lane_count())
                            ),
                        )
                    })
                    .collect();
                cx.overlay(
                    ActionsDialog::new(
                        self.env.clone(),
                        &em::chart_add_title(),
                        items,
                        pick(CHART),
                    )
                    .with_note(&em::chart_add_note()),
                    true,
                );
            }
            "remove" => {
                let editor = self.editor.clone();
                cx.overlay(
                    ConfirmDialog::new(
                        self.env.clone(),
                        &em::chart_remove_title(),
                        &em::chart_remove_body(),
                        &em::chart_remove_yes(),
                        Rc::new(move |cx| {
                            editor.borrow_mut().remove_chart();
                            cx.broadcast(Message::new(CHANGED));
                        }),
                    ),
                    true,
                );
            }
            other => {
                if let Some(layout) = other.strip_prefix("add:") {
                    let layout = layout.to_string();
                    self.edit(|e| e.add_chart(&layout, ddi_chart::Difficulty::Edit));
                    self.say(em::status_chart_added());
                    return;
                }
                let (value, numeric) = match other {
                    "meter" => (info.meter.to_string(), true),
                    "name" => (info.name.clone(), false),
                    "description" => (info.description.clone(), false),
                    "credit" => (info.credit.clone(), false),
                    _ => return,
                };
                let field = other.to_string();
                let title = em::chart_field(other);
                let dialog = self.value_dialog(&title, "", &value, move |e, t| {
                    let mut info = e.chart_info();
                    match field.as_str() {
                        "meter" => {
                            info.meter = t
                                .parse::<u32>()
                                .map_err(|_| String::from(em::error_meter()))?
                        }
                        "name" => info.name = t.into(),
                        "description" => info.description = t.into(),
                        "credit" => info.credit = t.into(),
                        _ => {}
                    }
                    e.set_chart_info(info);
                    Ok(())
                });
                if numeric {
                    cx.overlay(
                        dialog.numbers(Numbers::scalar(
                            info.meter as f64,
                            1.0,
                            0.0,
                            u32::MAX as f64,
                        )),
                        true,
                    );
                } else {
                    cx.overlay(dialog, true);
                }
            }
        }
    }

    // ---------------------------------------------------------------------
    // Input.
    // ---------------------------------------------------------------------

    fn lane_key(code: &str) -> Option<u8> {
        let d = code.strip_prefix("Digit")?.parse::<u8>().ok()?;
        Some(if d == 0 { 9 } else { d - 1 })
    }

    fn key(&mut self, k: &crate::KeyEvent, cx: &mut Cx) -> Handled {
        if k.code.starts_with("Shift") {
            self.shift = k.down;
            return Handled::No;
        }
        if let Some(lane) = Self::lane_key(&k.code)
            && !k.modifiers.any_but_shift()
        {
            if !k.down {
                if let Some(at) = self.held.iter().position(|l| *l == lane) {
                    self.held.remove(at);
                    self.editor.borrow_mut().release(lane);
                }
                return Handled::Yes;
            }
            if k.repeat || lane >= self.editor.borrow().lanes() {
                return Handled::Yes;
            }
            self.held.push(lane);
            self.edit(|e| e.press(lane));
            return Handled::Yes;
        }
        if !k.down || k.composing {
            return Handled::No;
        }
        let command = k.modifiers.command();
        let shift = k.modifiers.shift || self.shift;
        let key = k.key.to_ascii_lowercase();
        match (command, k.code.as_str()) {
            (true, "KeyZ") if shift => self.edit(Editor::redo),
            (true, "KeyZ") => self.edit(Editor::undo),
            (true, "KeyY") => self.edit(Editor::redo),
            (true, "KeyC") => {
                self.edit(Editor::copy);
                self.say(em::status_copied());
            }
            (true, "KeyX") => self.edit(Editor::cut),
            (true, "KeyV") => self.edit(Editor::paste),
            (true, "KeyA") => self.edit(Editor::select_all),
            (true, "KeyS") => self.save(cx),
            (true, _) => return Handled::No,
            (false, "PageUp") => self.edit(|e| e.move_measures(-1, shift)),
            (false, "PageDown") => self.edit(|e| e.move_measures(1, shift)),
            (false, "Home") => self.edit(|e| e.set_cursor(Tick::ZERO, shift)),
            (false, "End") => self.edit(|e| {
                let end = e.end();
                e.set_cursor(end, shift)
            }),
            (false, "Delete") => self.edit(Editor::delete_selection),
            (false, "ArrowUp") if k.modifiers.alt => self.edit(|e| e.shift_selection(-1)),
            (false, "ArrowDown") if k.modifiers.alt => self.edit(|e| e.shift_selection(1)),
            (false, "BracketLeft") => self.edit(|e| e.shift_selection(-1)),
            (false, "BracketRight") => self.edit(|e| e.shift_selection(1)),
            (false, "Minus") => self.zoom(-1),
            (false, "Equal") => self.zoom(1),
            _ if k.modifiers.any_but_shift() => return Handled::No,
            _ => match key.as_str() {
                "m" => self.edit(|e| e.turn_selection(Turn::Mirror)),
                "n" => self.next_tool(if shift { -1 } else { 1 }),
                "p" => self.playtest(true, shift, cx),
                "t" => self.open_timing(cx),
                "b" => self.ask_segment(SegmentKind::Bpm, cx),
                "i" => self.open_song(cx),
                "c" => self.open_chart(cx),
                "v" => self.toggle_view(),
                "f" => self.toggle_plates(),
                "k" => self.toggle_sound(shift),
                "r" if !k.repeat => self.record(shift, cx),
                "g" => self.toggle_audio(shift),
                "y" if shift => self.apply_tap(false),
                "y" if !k.repeat => self.tap(k.time, cx),
                "y" => {}
                _ => return Handled::No,
            },
        }
        Handled::Yes
    }

    /// Where a point on the field is: its lane (none left or right of
    /// them) and its tick on the snap's grid.
    fn field_point(&self, pos: [f32; 2]) -> (Option<u8>, Tick) {
        let g = &self.geo;
        let p = [pos[0] / g.zoom, pos[1] / g.zoom];
        let lanes = self.editor.borrow().lanes();
        let l = ((p[0] - g.lanes_x) / g.lane_w).floor();
        let lane = (l >= 0.0 && l < f32::from(lanes)).then_some(l as u8);
        let e = self.editor.borrow();
        let timing = e.timing();
        let m = self.mapping(timing);
        let tick = match m.play {
            // The play view: the row drawn nearest.
            Some(_) => m.row_at(timing, p[1], e.step()),
            None => Tick(self.tick_at_y(p[1]).round() as i64),
        };
        (lane, e.snap_tick(tick))
    }

    fn pointer(
        &mut self,
        target: &Option<hit::Target>,
        gesture: &Gesture,
        pos: [f32; 2],
        cx: &mut Cx,
    ) -> Handled {
        let Some(t) = target else {
            return Handled::No;
        };
        if let Some(name) = t.chain.iter().find_map(|n| n.strip_prefix("Button.")) {
            if *gesture == Gesture::Tap {
                match name {
                    "Back" => self.back(cx),
                    "Menu" => self.open_menu(cx),
                    "View" => self.toggle_view(),
                    "Audio" => self.toggle_audio(false),
                    "Save" => self.save(cx),
                    "Play" => self.playtest(true, false, cx),
                    _ => {}
                }
            }
            return Handled::Yes;
        }
        if t.within("Overview") || t.within("OverviewMarks") {
            self.overview_pointer(gesture, pos, cx);
            return Handled::Yes;
        }
        if *gesture == Gesture::Tap && t.within("Panel.Sounds") {
            self.toggle_sound(false);
            return Handled::Yes;
        }
        if *gesture == Gesture::Tap && t.within("Panel.Tap") {
            self.apply_tap(false);
            return Handled::Yes;
        }
        if !t.within("FieldLayer") {
            return Handled::No;
        }
        let (lane, tick) = self.field_point(pos);
        match gesture {
            Gesture::Press => {
                self.controller_anchor = None;
                self.drag = Some(Drag {
                    lane,
                    from: tick,
                    to: tick,
                    moved: false,
                });
            }
            Gesture::Tap => {
                self.drag = None;
                match lane {
                    Some(lane) => {
                        self.edit(|e| {
                            e.toggle_at(lane, tick);
                            e.set_cursor(tick, false);
                        });
                    }
                    None => self.edit(|e| e.set_cursor(tick, false)),
                }
            }
            Gesture::DragStart | Gesture::Drag { .. } => {
                if let Some(d) = &mut self.drag {
                    d.to = tick;
                    d.moved = true;
                    // Left of the lanes, a drag selects rows.
                    if d.lane.is_none() {
                        let (a, b) = (d.from, d.to);
                        self.edit(|e| e.select(a, b));
                    } else {
                        self.changed();
                    }
                }
            }
            Gesture::DragEnd { .. } | Gesture::Flick { .. } | Gesture::Release => {
                if let Some(d) = self.drag.take()
                    && d.moved
                    && let Some(lane) = d.lane
                {
                    self.edit(|e| {
                        e.place_long(lane, d.from, tick);
                        e.set_cursor(d.from.min(tick), false);
                    });
                }
            }
            Gesture::Cancel => self.drag = None,
            Gesture::LongPress => {}
        }
        Handled::Yes
    }
}

/// A message the dialogs send back: an action's id picked.
/// How a song's field is shown and set.
#[derive(Clone, Copy)]
enum SongField {
    Text(fn(&mut SongInfo) -> &mut String),
    /// A file in the song's folder, none when empty.
    File(fn(&mut SongInfo) -> &mut Option<String>),
    /// Seconds, not negative.
    Seconds(fn(&mut SongInfo) -> &mut f64),
    DisplayBpm,
}

/// The song's fields as the Song menu lists them: id (its key in the
/// messages, `editor-song-item`), kind.
const SONG_FIELDS: [(&str, SongField); 13] = [
    ("title", SongField::Text(|i| &mut i.title)),
    ("subtitle", SongField::Text(|i| &mut i.subtitle)),
    ("artist", SongField::Text(|i| &mut i.artist)),
    ("title_translit", SongField::Text(|i| &mut i.title_translit)),
    (
        "artist_translit",
        SongField::Text(|i| &mut i.artist_translit),
    ),
    ("genre", SongField::Text(|i| &mut i.genre)),
    ("credit", SongField::Text(|i| &mut i.credit)),
    ("music", SongField::File(|i| &mut i.music)),
    ("banner", SongField::File(|i| &mut i.banner)),
    ("background", SongField::File(|i| &mut i.background)),
    (
        "preview_start",
        SongField::Seconds(|i| &mut i.preview_start),
    ),
    (
        "preview_length",
        SongField::Seconds(|i| &mut i.preview_length),
    ),
    ("display_bpm", SongField::DisplayBpm),
];

impl SongField {
    /// Its value as its dialog shows it.
    fn value(self, info: &mut SongInfo) -> String {
        match self {
            SongField::Text(f) => f(info).clone(),
            SongField::File(f) => f(info).clone().unwrap_or_default(),
            SongField::Seconds(f) => trim_number(*f(info)),
            SongField::DisplayBpm => display_bpm_text(info.display_bpm),
        }
    }

    /// Its line in the menu (field `id`'s).
    fn line(self, id: &str, info: &mut SongInfo) -> UiText {
        let value = match self {
            SongField::File(f) => f(info).clone().unwrap_or_else(|| "—".into()),
            _ => self.value(info),
        };
        em::song_item(id, value)
    }

    /// What its dialog says under its title.
    fn note(self) -> String {
        match self {
            SongField::File(_) => em::song_file_note().into(),
            SongField::DisplayBpm => em::song_display_bpm_note().into(),
            _ => String::new(),
        }
    }

    /// Sets it from its dialog's text.
    fn set(self, info: &mut SongInfo, t: &str) -> Result<(), String> {
        match self {
            SongField::Text(f) => *f(info) = t.into(),
            SongField::File(f) => *f(info) = (!t.is_empty()).then(|| t.to_string()),
            SongField::Seconds(f) => *f(info) = parse_number(t)?.max(0.0),
            SongField::DisplayBpm => info.display_bpm = parse_display_bpm(t)?,
        }
        Ok(())
    }
}

/// The menus' picks, each with its item's `Id`: the editor's menu's,
/// the timing's, the song's and the chart's.
pub(super) const ACTION: &str = "EditorAction";
pub(super) const TIMING: &str = "EditorTiming";
pub(super) const SONG: &str = "EditorSong";
pub(super) const CHART: &str = "EditorChart";
/// Leave confirmed, the changes discarded (`Action`: `back`, or `quit`
/// where the window is to close).
const LEAVE: &str = "EditorLeave";
/// The leave question's Save: saved first, then left (`Action` as
/// [`LEAVE`]'s).
const LEAVE_SAVE: &str = "EditorLeaveSave";

fn parse_number(t: &str) -> Result<f64, String> {
    t.trim()
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .ok_or_else(|| em::error_not_number(t).into())
}

/// A segment's values as typed ([`parse_segment`] reads them back).
fn segment_text(s: &Segment) -> String {
    match s {
        Segment::Bpm(v) | Segment::Stop(v) | Segment::Delay(v) | Segment::Scroll(v) => {
            trim_number(*v)
        }
        Segment::Warp(l) | Segment::Fake(l) => trim_number(l.beat()),
        Segment::Speed { ratio, delay, unit } => format!(
            "{} {} {}",
            trim_number(*ratio),
            trim_number(*delay),
            match unit {
                ddi_chart::SpeedUnit::Beats => "beats",
                ddi_chart::SpeedUnit::Seconds => "s",
            }
        ),
        Segment::TimeSignature(a, b) => format!("{a}/{b}"),
        Segment::TickCount(t) => t.to_string(),
        Segment::Combo(a, b) => format!("{a}/{b}"),
        Segment::Label(s) => s.clone(),
    }
}

/// A segment of `kind` from its typed values.
fn parse_segment(kind: SegmentKind, t: &str) -> Result<Segment, String> {
    let whole = |s: &str| {
        s.trim()
            .parse::<u32>()
            .map_err(|_| String::from(em::error_not_whole(s)))
    };
    let pair = |t: &str| -> Result<(u32, u32), String> {
        match t.split_once('/') {
            Some((a, b)) => Ok((whole(a)?, whole(b)?)),
            None => {
                let a = whole(t)?;
                Ok((a, a))
            }
        }
    };
    Ok(match kind {
        SegmentKind::Bpm => Segment::Bpm(parse_number(t)?),
        SegmentKind::Stop => Segment::Stop(parse_number(t)?),
        SegmentKind::Delay => Segment::Delay(parse_number(t)?),
        SegmentKind::Warp => Segment::Warp(Tick::from_beat_f64(parse_number(t)?)),
        SegmentKind::Fake => Segment::Fake(Tick::from_beat_f64(parse_number(t)?)),
        SegmentKind::Scroll => Segment::Scroll(parse_number(t)?),
        SegmentKind::Speed => {
            let parts: Vec<&str> = t.split_whitespace().collect();
            let ratio = parse_number(parts.first().copied().unwrap_or(""))?;
            let delay = match parts.get(1) {
                Some(d) => parse_number(d)?,
                None => 0.0,
            };
            let unit = match parts.get(2).map(|u| u.to_ascii_lowercase()) {
                Some(u) if u.starts_with('s') => ddi_chart::SpeedUnit::Seconds,
                _ => ddi_chart::SpeedUnit::Beats,
            };
            Segment::Speed { ratio, delay, unit }
        }
        SegmentKind::TimeSignature => {
            let (a, b) = t
                .split_once('/')
                .ok_or_else(|| String::from(em::error_time_signature()))?;
            Segment::TimeSignature(whole(a)?, whole(b)?)
        }
        SegmentKind::TickCount => Segment::TickCount(whole(t)?),
        SegmentKind::Combo => {
            let (a, b) = pair(t)?;
            Segment::Combo(a, b)
        }
        SegmentKind::Label => Segment::Label(t.into()),
    })
}

fn display_bpm_text(b: DisplayBpm) -> String {
    match b {
        DisplayBpm::Actual => String::new(),
        DisplayBpm::Single(v) => trim_number(v),
        DisplayBpm::Range(a, c) => format!("{}-{}", trim_number(a), trim_number(c)),
        DisplayBpm::Random => "*".into(),
    }
}

fn parse_display_bpm(t: &str) -> Result<DisplayBpm, String> {
    let t = t.trim();
    if t.is_empty() {
        return Ok(DisplayBpm::Actual);
    }
    if t == "*" {
        return Ok(DisplayBpm::Random);
    }
    // A range "100-200" (the second number not negative).
    if let Some((a, b)) = t.split_once('-').filter(|(a, _)| !a.is_empty()) {
        return Ok(DisplayBpm::Range(parse_number(a)?, parse_number(b)?));
    }
    Ok(DisplayBpm::Single(parse_number(t)?))
}

impl Screen for EditorScreen {
    fn presentation(&self) -> Option<crate::look::Presentation<'_>> {
        Some(self.env.presentation())
    }

    fn name(&self) -> &str {
        "editor"
    }

    fn build(&mut self, cx: &mut Cx) -> Actor {
        self.shown = self.editor.borrow().cursor().0 as f64;
        let mut root = self.tree(cx);
        super::transitions_whole(&mut root, &self.env);
        self.publish();
        root
    }

    fn key_releases(&self) -> bool {
        true
    }

    /// Unsaved changes: the editor asks before it is left, by the
    /// browser's Back and the window's close too.
    fn guards_leaving(&self) -> bool {
        !self.left && self.editor.borrow().is_dirty()
    }

    fn separate_controller_start(&self) -> bool {
        true
    }

    fn focusables(&self) -> Vec<crate::nav::Focusable> {
        vec![
            crate::nav::Focusable::new_list("FieldLayer"),
            crate::nav::Focusable::new("More"),
        ]
    }

    fn raw_input(&self) -> bool {
        // Recording: keys and controls as they are, the lanes a play's.
        self.recording()
    }

    /// Recording is gameplay (presses timed as a play's), the field
    /// following the music or gliding not at rest (round PA2).
    fn waiting(&self) -> Waiting {
        if self.recording() {
            Waiting::Gameplay
        } else if self.moving() {
            Waiting::NotYet
        } else {
            Waiting::OnPlayer
        }
    }

    fn moving(&self) -> bool {
        // The field gliding to its cursor or following the music.
        self.listening || (self.shown - self.editor.borrow().cursor().0 as f64).abs() > 0.01
    }

    fn animating(&self) -> bool {
        // Frames come while the field glides or follows the music.
        self.live.animating(&self.env)
            || self.listening
            || (self.shown - self.editor.borrow().cursor().0 as f64).abs() > 0.01
    }

    fn wake_at(&self) -> Option<f64> {
        // The autosave, while changes are not kept.
        let e = self.editor.borrow();
        let autosave = (e.is_dirty() && e.revision() != self.autosaved.0 && self.host.is_some())
            .then_some(self.autosaved.1 + autosave::EVERY);
        // And the overview, while the shell makes it.
        match (autosave, self.sound_wake()) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    fn update(&mut self, dt: f32, root: &mut Actor, cx: &mut Cx) {
        self.live.tick(root, "Wordmark", &self.env, cx);
        // The autosave, while there are changes not kept yet.
        let (dirty, revision) = {
            let e = self.editor.borrow();
            (e.is_dirty(), e.revision())
        };
        if dirty && revision != self.autosaved.0 && cx.time() - self.autosaved.1 >= autosave::EVERY
        {
            self.autosaved = (revision, cx.time());
            self.call(EditorCall::Autosave, cx);
        }
        self.sound_update(cx);
        if self.listening {
            match self.host.as_ref().and_then(|h| h.music_time()) {
                Some(t) => {
                    let beat = self.editor.borrow().timing().beat_at(t);
                    self.shown = beat * TICKS_PER_BEAT as f64;
                    self.heard = Some(t);
                    self.pass_notes(t);
                    self.record_update(t, cx);
                }
                None => self.stop_listening(cx),
            }
        } else {
            let target = self.editor.borrow().cursor().0 as f64;
            if self.env.reduced() {
                self.shown = target;
            } else {
                // Glides there in about a tenth of a second.
                let k = 1.0 - (-f64::from(dt) * 30.0).exp();
                self.shown += (target - self.shown) * k;
                if (target - self.shown).abs() < 0.05 {
                    self.shown = target;
                }
            }
        }
        self.refresh(root, cx);
    }

    fn message(&mut self, m: &Message, root: &mut Actor, cx: &mut Cx) {
        if m.name == crate::controller_hints::CHANGED {
            let footer = self.footer(cx);
            if let Some(old) = crate::hit::find_mut(root, "Footer") {
                *old = footer;
            }
        }
        if m.name == "Editor.Tap" {
            if let Some(time) = m.num("Time") {
                self.tap(time * 1000.0, cx);
            }
            if let Some(action) = m.str("Action") {
                match action {
                    "Apply" => self.apply_tap(false),
                    "ApplyOffset" => self.apply_tap(true),
                    "Reset" => self.sound.taps.clear(),
                    _ => {}
                }
            }
            let text = self.sound.taps.estimate().map_or_else(
                || em::tap_count(self.sound.taps.len()),
                |e| em::tap_estimate(format!("{:.2}", e.bpm), e.taps),
            );
            cx.broadcast(Message::new("Editor.TapStatus").with("Text", Param::Str(text.into())));
        }
        let id = m.str("Action").unwrap_or_default();
        match m.name.as_str() {
            CHANGED => self.changed(),
            ACTION => self.action(id, cx),
            TIMING => self.timing_action(id, cx),
            SONG => self.song_action(id, cx),
            CHART => self.chart_action(id, cx),
            LEAVE => {
                self.left_now(id == "quit", cx);
                return;
            }
            LEAVE_SAVE => {
                // Left once the save ends well (its own question, where
                // it replaces a file, comes first).
                self.save_then(Some(id == "quit"), cx);
            }
            // The window is to close: asked here, where the editor is
            // the screen shown.
            crate::ui::CLOSE_REQUESTED if cx.is_current_screen() && !self.left => {
                self.leave(true, cx);
            }
            AUTOSAVE_FAILED => {
                // Tried again at the next turn of the autosave's clock.
                self.autosaved = (None, cx.time());
                if !std::mem::replace(&mut self.autosave_said, true) {
                    let why = super::errors::error_text(m.str("Error").unwrap_or_default());
                    self.say(em::status_autosave_failed(why));
                }
            }
            SAVED => match (m.int("Revision"), m.str("Error")) {
                (_, Some(e)) => {
                    self.after_save = None;
                    self.say(em::status_not_saved(super::errors::error_text(e)))
                }
                (Some(r), _) => {
                    let r = (r >= 0).then_some(r as u64);
                    self.editor.borrow_mut().mark_saved_at(r);
                    self.place.new_song = false;
                    self.autosave_said = false;
                    self.say(em::status_saved());
                    // The leave question's Save: left now, unless the
                    // song was edited again meanwhile.
                    if let Some(quit) = self.after_save.take()
                        && !self.editor.borrow().is_dirty()
                    {
                        self.call(EditorCall::Leave, cx);
                        self.left_now(quit, cx);
                        return;
                    }
                }
                _ => {}
            },
            _ => {}
        }
        self.refresh(root, cx);
    }

    fn input(&mut self, input: &Input, root: &mut Actor, cx: &mut Cx) -> Handled {
        if self.recording() {
            let handled = self.record_input_event(input, cx);
            self.refresh(root, cx);
            return handled;
        }
        let handled = match input {
            Input::Menu { action, repeat } => {
                let shift = self.shift;
                match action {
                    MenuAction::Up if cx.focused() == Some("More") && !cx.menu_from_keyboard() => {
                        cx.enter_chrome()
                    }
                    MenuAction::Up
                        if self.editor.borrow().cursor() == Tick::ZERO
                            && !repeat
                            && !cx.menu_from_keyboard() =>
                    {
                        cx.focus("More");
                    }
                    MenuAction::Down
                        if cx.focused() == Some("More") && !cx.menu_from_keyboard() =>
                    {
                        cx.focus("FieldLayer");
                    }
                    MenuAction::Start | MenuAction::ControllerStart
                        if cx.focused() == Some("More") && !cx.menu_from_keyboard() =>
                    {
                        self.open_menu(cx)
                    }
                    MenuAction::Up => self.edit(|e| e.move_snaps(-1, shift)),
                    MenuAction::Down => self.edit(|e| e.move_snaps(1, shift)),
                    MenuAction::Left => {
                        self.edit(|e| e.change_snap(-1));
                        let s = self.editor.borrow().snap();
                        self.say(em::status_snap(s));
                    }
                    MenuAction::Right => {
                        self.edit(|e| e.change_snap(1));
                        let s = self.editor.borrow().snap();
                        self.say(em::status_snap(s));
                    }
                    MenuAction::Start if !cx.menu_from_keyboard() => self.controller_place(),
                    MenuAction::Start | MenuAction::ControllerStart => self.listen(cx),
                    MenuAction::Select | MenuAction::More => self.open_menu(cx),
                    MenuAction::Previous => self.controller_lane(-1),
                    MenuAction::Next => self.controller_lane(1),
                    MenuAction::Back if self.controller_anchor.take().is_some() => {
                        self.say(em::status_long_canceled())
                    }
                    MenuAction::Back if self.range_anchor.take().is_some() => {
                        self.say(em::status_range_canceled())
                    }
                    MenuAction::Back => self.back(cx),
                }
                Handled::Yes
            }
            Input::Activate { name } if name == "More" => {
                self.open_menu(cx);
                Handled::Yes
            }
            Input::Key(k) => {
                if k.down {
                    self.controller_anchor = None;
                }
                self.key(k, cx)
            }
            Input::Pointer {
                target,
                gesture,
                pos,
                ..
            } => self.pointer(target, gesture, *pos, cx),
            Input::Wheel {
                target,
                delta,
                kind,
                ..
            } if target.as_ref().is_some_and(|t| t.within("FieldLayer")) => {
                let steps = match kind {
                    WheelKind::Notch => delta[1].signum() as i64,
                    WheelKind::Precise => {
                        self.scroll += delta[1];
                        let px = {
                            let e = self.editor.borrow();
                            let beat_h = self.mapping(e.timing()).beat_height(e.timing());
                            e.step() as f32 / TICKS_PER_BEAT as f32 * beat_h
                        };
                        let n = (self.scroll / px.max(4.0)).trunc();
                        self.scroll -= n * px.max(4.0);
                        n as i64
                    }
                };
                if steps != 0 {
                    let shift = self.shift;
                    self.edit(|e| e.move_snaps(steps, shift));
                }
                Handled::Yes
            }
            Input::CancelDirections => {
                for lane in std::mem::take(&mut self.held) {
                    self.editor.borrow_mut().release(lane);
                }
                self.shift = false;
                Handled::No
            }
            _ => Handled::No,
        };
        self.refresh(root, cx);
        handled
    }
}

#[path = "editor_sound.rs"]
mod sound;

#[path = "editor_record.rs"]
mod record;
pub use record::{RecordInput, RecordView};

#[cfg(test)]
#[path = "editor_record_tests.rs"]
mod record_tests;

#[path = "editor_audio.rs"]
pub mod audio;

#[cfg(test)]
#[path = "editor_sound_tests.rs"]
mod sound_tests;

#[cfg(test)]
#[path = "editor_tests.rs"]
mod tests;
