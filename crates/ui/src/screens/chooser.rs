//! A chooser (plan `ui-levels`, 4.3 and stage 5): every choice
//! of an option side by side, each drawn as it would look in the game,
//! opened over Options from a row that has one (Enter, Start, a tap on
//! its label or its mark; Left and Right still step the row in place).
//!
//! - **Tiles**: one a choice, in a grid over the whole area between the
//!   header and the footer, Options' field preview covered (round CH3);
//!   the chosen one marked, the focus on it at first. A tile's picture is
//!   a still the shell's field preview draws once for that choice
//!   ([`Picture::Still`], [`Stills`]: the tile shows its name and
//!   "Drawing…" until it is in, and fills in as it comes, never waiting
//!   for the others), drawn live where the chooser's [`Liveness`] says,
//!   or a drawing made here by the 2D pass ([`Picture::Drawn`]).
//! - **Keys, pads and touch**: the arrows (a pad's directions) move,
//!   the shoulders (Tab) go to the previous and the next tile, Enter
//!   (Start, a tap) picks, Back (a tap outside, Close) closes without a
//!   change. A wheel or a drag scrolls a grid taller than its room.
//! - **Groups**: a chooser may set more than one row (Behind the field's
//!   two strips): each group is a row's choices under its heading, the
//!   tiles of one showing the other's value as it is. A pick in a chooser
//!   of one strip closes it; in one of two strips it is stored at once
//!   and the chooser stays open, the focus on the choice picked, until
//!   Done or Back ([`STAYS_OPEN`]).
//! - **However it goes** (its own Back, a `surface` closing it, its page
//!   dropped), its tiles are given up ([`Stills::owner`]) and Options
//!   uncovered.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::{Rc, Weak};

use ddi_actor::{Actor, Kind, Sprite};
use ddi_l10n::msg::{common, options as m};

use super::{Env, frame, left};
use crate::gesture::Gesture;
use crate::hit;
use crate::look::{self, call, quad, quad_at};
use crate::message::Message;
use crate::nav::{Focusable, MenuAction};
use crate::request::UiRequest;
use crate::screen::{Cx, Handled, Input, Screen};
use crate::state::settings::Settings;

/// A still a chooser asks the shell for: `settings` drawn as Options'
/// field preview would draw them, frozen, `size` physical pixels, shown
/// as the image `source`.
#[derive(Clone, Debug, PartialEq)]
pub struct Still {
    pub source: String,
    pub settings: Settings,
    pub size: [u32; 2],
    /// What it draws.
    pub subject: Subject,
    /// Drawn live too, every frame, its phrase scrolling (or its
    /// generated background running on, its scene round its loop), as the
    /// image [`live_source`] of `source` (the still stays under it).
    pub live: bool,
    /// A second still drawn beside this one in the same picture (round
    /// PX-G, [`StillPicture::pair`]): this one in the left part, that one
    /// in the right, [`PAIR_GAP`] of the width between; each drawn as a
    /// still of its own (its own layout and skin), then put together.
    pub beside: Option<Box<Still>>,
    /// This one's share of the width where [`Still::beside`] is drawn
    /// beside it ([`StillPicture::share`]): the shell takes the parts'
    /// widths from it and the picture's size as finally asked, which a
    /// card sets after the request.
    pub share: f32,
    /// The share of the height left clear under a pair's parts
    /// ([`StillPicture::foot`]).
    pub foot: f32,
}

/// What a still draws: one of four.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Subject {
    /// The field as Options' preview draws the settings
    /// ([`StillPicture::field`]).
    #[default]
    Field,
    /// A made-up phrase of notes drawn in the settings' skin, in the
    /// field's place, the lanes filling the width its places give.
    Phrase(ddi_engine::demo::Phrase),
    /// The settings' generated background rather than the field
    /// ([`StillPicture::generated`]): its look in their palette filling
    /// the picture, at one moment of a bundled song's music.
    Generated,
    /// A small play staged for the picture ([`StillPicture::scene`]):
    /// its notes judged by the presses it names, drawn by the field
    /// preview as a play draws them, at its moment (live: round its loop
    /// on [`Stills::clock`]).
    Scene(Box<ddi_engine::demo::scene::Scene>),
}

impl Subject {
    pub fn phrase(&self) -> Option<&ddi_engine::demo::Phrase> {
        match self {
            Subject::Phrase(p) => Some(p),
            _ => None,
        }
    }

    pub fn phrase_mut(&mut self) -> Option<&mut ddi_engine::demo::Phrase> {
        match self {
            Subject::Phrase(p) => Some(p),
            _ => None,
        }
    }

    pub fn scene(&self) -> Option<&ddi_engine::demo::scene::Scene> {
        match self {
            Subject::Scene(s) => Some(&**s),
            _ => None,
        }
    }

    pub fn scene_mut(&mut self) -> Option<&mut ddi_engine::demo::scene::Scene> {
        match self {
            Subject::Scene(s) => Some(&mut **s),
            _ => None,
        }
    }

    pub fn is_generated(&self) -> bool {
        matches!(self, Subject::Generated)
    }
}

/// The share of a pair's width between its two stills
/// ([`StillPicture::pair`]): each is `(1 - PAIR_GAP) / 2` of it.
pub const PAIR_GAP: f32 = 0.12;

/// The messages a shell broadcasts with a new GPU device: desktop's
/// recovery from a lost one, and the web's (a new device, a new canvas).
pub const DEVICE_RECOVERED: &str = "DeviceRecovered";
pub const DEVICE_CHANGED: &str = "DeviceChanged";

/// The image a live tile's frames are given the painter as.
pub fn live_source(source: &str) -> String {
    format!("{source}#live")
}

/// A chooser's stills ([`UiRequest::Stills`]); the shell puts each
/// source in `drawn` once its image is the painter's.
#[derive(Clone, Debug, Default)]
pub struct Stills {
    pub stills: Vec<Still>,
    pub drawn: Rc<RefCell<HashSet<String>>>,
    /// The live tiles' clock (seconds; the chooser sets it each frame from
    /// the UI's), one for every tile, so that they move in step.
    pub clock: Rc<Cell<f64>>,
    /// What is asked of the shell ([`Ask`]): `stills` drawn, or the
    /// renderers made ahead, or only those of `stills` kept already.
    pub ask: Ask,
    /// The chooser that asked, alive while it is: a shell gives its
    /// tiles up once it is gone, however it went (its Back, a `surface`
    /// closing it, its page going).
    pub owner: Weak<()>,
}

/// What a [`Stills`] asks of the shell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ask {
    /// Its stills, drawn where they are not kept (none: those asked
    /// before given up).
    #[default]
    Draw,
    /// Only the stills' renderers made ahead, while Options idles (the
    /// first chooser then makes none under its opening); its stills
    /// none, nothing else asked or given up.
    Warm,
    /// Only those of its stills kept already (drawn ahead, round PL),
    /// given at once; none drawn for it, no renderer made, the skin left
    /// as it is. Settings' home asks so under its entrance, then
    /// [`Ask::Draw`] once it has idled.
    KeptOnly,
}

impl Stills {
    /// Only those kept already wanted, none drawn ([`Ask::KeptOnly`]).
    pub fn kept_only(&self) -> bool {
        self.ask == Ask::KeptOnly
    }

    /// Only the renderers made ahead ([`Ask::Warm`]).
    pub fn warms(&self) -> bool {
        self.ask == Ask::Warm
    }

    /// A request to make the renderers ahead ([`Ask::Warm`]).
    pub fn warm() -> Stills {
        Stills {
            ask: Ask::Warm,
            ..Stills::default()
        }
    }
}

impl PartialEq for Stills {
    fn eq(&self, o: &Stills) -> bool {
        self.stills == o.stills
            && self.ask == o.ask
            && Rc::ptr_eq(&self.drawn, &o.drawn)
            && Rc::ptr_eq(&self.clock, &o.clock)
            && Weak::ptr_eq(&self.owner, &o.owner)
    }
}

/// A frame's [`UiRequest::Stills`] as a shell keeps them until its next
/// frame takes them (both shells): the chooser's last want or give-up,
/// and apart from it whether the renderers are to be made ahead, which
/// never erases a want or a give-up (Options warms in the frame a chooser
/// closes: review 2, finding 1).
#[derive(Debug, Default)]
pub struct StillsInbox {
    want: Option<Stills>,
    warm: bool,
}

impl StillsInbox {
    pub fn push(&mut self, wanted: Stills) {
        match wanted.ask {
            Ask::Warm => self.warm = true,
            Ask::Draw | Ask::KeptOnly => self.want = Some(wanted),
        }
    }

    /// The want waiting to be taken, left in place (round PL follow-up:
    /// a shell gives what it keeps of it before it draws the frame).
    pub fn wanted(&self) -> Option<&Stills> {
        self.want.as_ref()
    }

    /// What came since the last take: the chooser's last want or give-up,
    /// and whether the renderers are to be made ahead.
    pub fn take(&mut self) -> (Option<Stills>, bool) {
        (self.want.take(), std::mem::take(&mut self.warm))
    }

    pub fn is_empty(&self) -> bool {
        self.want.is_none() && !self.warm
    }
}

/// Draws a tile's picture by the 2D pass, `size` virtual pixels, around
/// its middle (`[0, 0]`).
pub type DrawFn = Rc<dyn Fn(&Env, [f32; 2], &mut Cx) -> Actor>;

/// Draws a moving tile's picture by the 2D pass, as [`DrawFn`], `seconds`
/// into its motion (0 where it stands still: not live, reduced motion).
pub type MovingFn = Rc<dyn Fn(&Env, [f32; 2], f64, &mut Cx) -> Actor>;

/// What a tile shows.
#[derive(Clone)]
pub enum Picture {
    /// The field as Options' preview draws these settings (or a phrase
    /// of their own in their skin), a still, with a drawing of the 2D
    /// pass over it where it has one.
    Still(Box<StillPicture>),
    /// A drawing of the 2D pass.
    Drawn(DrawFn),
    /// A drawing of the 2D pass that moves where the tile is live (the
    /// cursor charging), drawn again each frame then.
    Moving(MovingFn),
}

impl Picture {
    /// Its still, where it is one (a scene's picture always is).
    pub fn into_still(self) -> Option<StillPicture> {
        match self {
            Picture::Still(p) => Some(*p),
            Picture::Drawn(_) | Picture::Moving(_) => None,
        }
    }
}

/// The least brightness of the backdrop behind every Settings scene,
/// framed round the field or the whole screen, and the least darkness of
/// the play's band over it (round PX-I's band, the lanes kept readable).
/// One sky floor for all of them since round PN (it was 0.6 round the
/// field and 0.8 behind the play's screen): brighter than a play's own
/// default (0.4) because a tile is small and its sky must read in it.
pub const SCENE_BACKDROP: [f32; 2] = [0.8, 0.8];

/// `settings` for a picture of `scene`: a scene framed round the field
/// shows the scenes' backdrop round it at least as [`SCENE_BACKDROP`]
/// says; a whole screen's as its settings say.
fn over_backdrop(settings: Settings, scene: &ddi_engine::demo::scene::Scene) -> Settings {
    match scene.framing {
        ddi_engine::demo::scene::Framing::Screen => settings,
        _ => backdrop_at_least(settings),
    }
}

/// `settings` with the backdrop and the band at least [`SCENE_BACKDROP`].
fn backdrop_at_least(mut settings: Settings) -> Settings {
    backdrop_floor(&mut settings);
    settings
}

/// The backdrop and the band in `s` raised to [`SCENE_BACKDROP`] where
/// they are below it.
pub(super) fn backdrop_floor(s: &mut Settings) {
    s.bg_brightness = s.bg_brightness.max(SCENE_BACKDROP[0]);
    s.field_filter = s.field_filter.max(SCENE_BACKDROP[1]);
}

/// A still's picture: the settings it is drawn with, the phrase drawn
/// where it is one, and what is drawn over it.
#[derive(Clone)]
pub struct StillPicture {
    pub settings: Settings,
    /// What it draws.
    pub subject: Subject,
    pub over: Option<DrawFn>,
    /// What is drawn over it in `over`'s place where its live frames show,
    /// drawn again each frame on the chooser's clock (the clock its live
    /// frames are drawn on): a mark that follows a scene's loop (round
    /// PX-E: a stray press's key down only round the press).
    pub over_live: Option<MovingFn>,
    /// Its `over` drawn again each frame while the tile is live (it shows
    /// what is heard: [`StillPicture::heard`]).
    pub moves: bool,
    /// A still drawn beside it in the same picture
    /// ([`StillPicture::pair`]).
    pub beside: Option<Box<StillPicture>>,
    /// Its share of the picture's width where [`StillPicture::beside`]
    /// is drawn beside it, the beside one taking the rest less
    /// [`PAIR_GAP`]: [`PAIR_HALF`], halves, but where a pair says
    /// otherwise ([`StillPicture::pair_sharing`], round PN).
    pub share: f32,
    /// Where [`StillPicture::beside`] is drawn beside it: the share of the
    /// picture's height left clear under both parts, for a row of their
    /// names ([`StillPicture::pair_above`], round PN's follow-up); 0, the
    /// parts the picture's height.
    pub foot: f32,
}

/// Each part's share of a pair's width, by default.
pub const PAIR_HALF: f32 = (1.0 - PAIR_GAP) / 2.0;

impl Still {
    /// A pair's two parts' sizes in pixels at its size: the left at its
    /// [`Still::share`] of the width (halves alike), the right the rest
    /// less [`PAIR_GAP`], both as tall as the picture less its
    /// [`Still::foot`].
    pub fn parts(&self) -> [[u32; 2]; 2] {
        let [w, h] = self.size;
        let gap = ((w as f32) * PAIR_GAP).round() as u32;
        let (left, right) = if self.share == PAIR_HALF {
            let half = ((w as f32) * (1.0 - PAIR_GAP) / 2.0).round().max(1.0) as u32;
            (half, half)
        } else {
            let right = ((w as f32) * (1.0 - PAIR_GAP - self.share)).round().max(1.0) as u32;
            (w.saturating_sub(right + gap).max(1), right)
        };
        let tall = ((h as f32) * (1.0 - self.foot)).round().max(1.0) as u32;
        [[left, tall], [right, tall]]
    }
}

/// A tile's framing is its still's: [`StillPicture::field`], the field
/// preview as Options shows it, the background at each side of the lanes
/// (Behind the arrows, whose subject is the background); or
/// [`StillPicture::field_alone`], the lanes the tile's width and nothing
/// else, a phrase made for the option in them (Arrows, Note colors, the
/// phrases of Limit jumps and its neighbors, the notes travelling down for
/// Appearance and Lane cover); or [`StillPicture::generated`], the
/// settings' generated background filling the picture, no field (Generated
/// background and its colors). Whether it moves is the chooser's
/// [`Liveness`].
/// A picture `size` virtual pixels big in pixels at `k` pixels a virtual
/// one (the zoom times the device's scale), one at the least.
pub fn px([w, h]: [f32; 2], k: f32) -> [u32; 2] {
    [
        (w * k).round().max(1.0) as u32,
        (h * k).round().max(1.0) as u32,
    ]
}

/// A still as it is drawn once in: its texture, `size` and its corners
/// `radius` round, named `Picture` (`px` its texture's longest side in
/// virtual pixels, as asked of [`Cx::texture`]), and what is drawn over
/// it, named `Over`, the same size.
pub(super) fn still_drawn(
    env: &Env,
    source: &str,
    size: [f32; 2],
    px: f32,
    radius: f32,
    over: Option<&DrawFn>,
    cx: &mut Cx,
) -> (Actor, Option<Actor>) {
    let texture = cx.texture(source, px);
    let mut p = Actor::new(Kind::Sprite(Sprite::quad(size)));
    p.name = "Picture".into();
    if let Kind::Sprite(s) = &mut p.kind {
        s.texture = texture;
    }
    call(&mut p, "cornerradius", &[radius]);
    let over = over.map(|draw| {
        let mut o = draw(env, size, cx);
        o.name = "Over".into();
        o
    });
    (p, over)
}

/// What shows where a still is not in yet: `text` (a word, or "…") at
/// `size`, at most `width` wide.
pub(super) fn still_waiting(env: &Env, text: &str, size: f32, width: f32) -> Actor {
    let mut wait = env.text("Drawing", text, size, 400, "Faint");
    call(&mut wait, "maxwidth", &[width]);
    wait
}

impl Picture {
    /// No picture: a tile of words alone.
    pub fn words() -> Picture {
        Picture::Drawn(Rc::new(|_, _, _| look::quad("Words", [0.0, 0.0], [0.0; 4])))
    }
}

impl StillPicture {
    /// A picture of `subject` in `settings`, nothing over it.
    fn of(settings: Settings, subject: Subject) -> StillPicture {
        StillPicture {
            settings,
            subject,
            over: None,
            over_live: None,
            moves: false,
            beside: None,
            share: PAIR_HALF,
            foot: 0.0,
        }
    }

    /// This picture asked of the shell as `source`, `size` pixels big,
    /// drawn `live` too.
    pub fn request(self, source: String, size: [u32; 2], live: bool) -> Still {
        // A pair is drawn once, never live; nor a part of a screen (round
        // PX-I, `Scene::part`). Its parts' sizes are the shell's, from its
        // share and foot and the size it is finally asked at.
        let (share, foot) = (self.share, self.foot);
        let beside = self.beside.map(|b| Box::new(b.request(String::new(), size, false)));
        let part = self.subject.scene().is_some_and(|s| s.part.is_some());
        Still {
            source,
            settings: self.settings,
            subject: self.subject,
            size,
            live: live && beside.is_none() && !part,
            beside,
            share,
            foot,
        }
    }

    /// Two stills side by side in one picture (round PX-G: a chart and
    /// the version the game makes of it, each in its layout's skin):
    /// `left` in the left part, `right` in the right, [`PAIR_GAP`] of the
    /// width between them, `over` drawn over the whole. Each part is
    /// drawn for its share of the picture (its phrase made for that
    /// shape); never live.
    pub fn pair(left: StillPicture, right: StillPicture, over: Option<DrawFn>) -> Picture {
        StillPicture::pair_sharing(left, right, PAIR_HALF, over)
    }

    /// [`StillPicture::pair`] with `left` taking `share` of the width
    /// (round PN: Pump arrows' "As above", the dance skin's receptors
    /// small beside its five-panel field), `right` the rest less
    /// [`PAIR_GAP`].
    /// [`StillPicture::pair`] with a row `foot` of the picture's height
    /// left clear under both parts, the tile's ground there, for what
    /// `over` writes in it (Holds' and Fail's names, round PN's
    /// follow-up: never over a note).
    pub fn pair_above(left: StillPicture, right: StillPicture, foot: f32, over: Option<DrawFn>) -> Picture {
        let mut p = StillPicture::pair(left, right, over);
        if let Picture::Still(s) = &mut p {
            s.foot = foot.clamp(0.0, 0.5);
        }
        p
    }

    pub fn pair_sharing(left: StillPicture, right: StillPicture, share: f32, over: Option<DrawFn>) -> Picture {
        Picture::Still(Box::new(StillPicture {
            over,
            over_live: None,
            moves: false,
            beside: Some(Box::new(right)),
            share: share.clamp(0.05, 1.0 - PAIR_GAP - 0.05),
            ..left
        }))
    }

    /// The field alone, `phrase` in it, for a part of a
    /// [`StillPicture::pair`] (or a dial's picture): over the scenes'
    /// backdrop as a scene framed round the field is ([`over_backdrop`]).
    pub fn phrase_part(settings: Settings, phrase: ddi_engine::demo::Phrase) -> StillPicture {
        StillPicture::of(backdrop_at_least(settings), Subject::Phrase(phrase))
    }

    pub fn field(settings: Settings) -> Picture {
        Picture::Still(Box::new(StillPicture::of(settings, Subject::Field)))
    }

    /// The generated background `settings` choose (their look in their
    /// palette, at their brightness), filling the picture.
    pub fn generated(settings: Settings) -> Picture {
        Picture::Still(Box::new(StillPicture::of(settings, Subject::Generated)))
    }

    /// The field alone, `phrase` in it, `over` drawn over it.
    pub fn field_alone(
        settings: Settings,
        phrase: ddi_engine::demo::Phrase,
        over: Option<DrawFn>,
    ) -> Picture {
        Picture::Still(Box::new(StillPicture {
            over,
            ..StillPicture::phrase_part(settings, phrase)
        }))
    }

    /// `scene` played in `settings` (their rules, options, skin and look)
    /// and drawn as a play draws it (round PX-A: a Settings row's picture
    /// drawn by the game's own renderer), `over` drawn over it.
    pub fn scene(
        settings: Settings,
        scene: ddi_engine::demo::scene::Scene,
        over: Option<DrawFn>,
    ) -> Picture {
        Picture::Still(Box::new(StillPicture {
            over,
            ..StillPicture::of_scene(settings, scene)
        }))
    }

    /// [`StillPicture::scene`] whose `over` shows what is heard of the
    /// tile's sound (round PX-D: the strip under Assist clap's and Mine
    /// sound's scenes), drawn again each frame while the tile is live.
    pub fn heard(
        settings: Settings,
        scene: ddi_engine::demo::scene::Scene,
        over: DrawFn,
    ) -> Picture {
        Picture::Still(Box::new(StillPicture {
            over: Some(over),
            moves: true,
            ..StillPicture::of_scene(settings, scene)
        }))
    }

    /// `scene` in `settings` over the scenes' backdrop ([`over_backdrop`]).
    fn of_scene(settings: Settings, scene: ddi_engine::demo::scene::Scene) -> StillPicture {
        let settings = over_backdrop(settings, &scene);
        StillPicture::of(settings, Subject::Scene(Box::new(scene)))
    }
}

/// A choice.
#[derive(Clone)]
pub struct Tile {
    /// Its group (the row it sets) and its value's index in that row.
    pub group: usize,
    pub value: usize,
    /// Its name under it (a message, or data: a skin's name).
    pub label: String,
    /// A line under the name where the choice needs one ("Imported").
    pub note: String,
    /// What it stands for where its name may be another's too (a sound
    /// output's id): by this, or by the name where empty, the focus finds
    /// its tile again as the row's choices change.
    pub key: String,
    pub picture: Picture,
}

impl Tile {
    /// Value `i` of a chooser of one row (its first group), named as the
    /// row names it.
    pub fn of(row: &super::data::OptionDef, i: usize, note: String, picture: Picture) -> Tile {
        Tile {
            group: 0,
            value: i,
            label: row.values()[i].clone(),
            note,
            key: String::new(),
            picture,
        }
    }

    /// The same, standing for `key`.
    pub fn standing_for(self, key: String) -> Tile {
        Tile { key, ..self }
    }
}

/// The row a group of tiles sets.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub id: String,
    /// Above its tiles (a chooser of two rows); none for one.
    pub heading: Option<String>,
    /// The value chosen now.
    pub chosen: usize,
}

/// A chooser's content.
#[derive(Clone)]
pub struct Spec {
    pub title: String,
    /// What it chooses, in two lines at most under the title.
    pub lead: String,
    /// How to read the pictures, in a line under the lead ("Faint notes
    /// are left out."); empty where they need none.
    pub legend: String,
    pub groups: Vec<Group>,
    pub tiles: Vec<Tile>,
    /// A tile's picture at its natural size (virtual pixels).
    pub picture: [f32; 2],
    /// The most tiles a row has where there is room (`0`: as many as
    /// fit).
    pub columns: usize,
    /// Which of its stills are drawn live too (round CH3).
    pub live: Liveness,
    /// The most lines a tile's note takes (an Explained tile's sentence,
    /// round ST5: up to four; elsewhere two).
    pub notes: usize,
    /// The pointer shown while the mouse is over a tile, by the tile's
    /// value (round PX-J: Cursor's tiles, each its own cursor), in place
    /// of the player's; `None`, the player's everywhere.
    pub pointer: Option<PointerFn>,
}

/// The pointer a chooser previews over its tile of value `v` ([`Spec::pointer`]).
pub type PointerFn = Rc<dyn Fn(usize) -> crate::cursor::Preview>;

/// The button in a pointer's picture ([`Spec::pointer`]), over which the
/// pointer takes its pressable form, lit only where the pointer itself is
/// on it.
pub const POINTER_BUTTON: &str = "PointerButton";

/// The pointers drawn in a pointer's picture, the plain one `…0` and the
/// pressable one `…1`, hidden while the pointer itself is in their tile.
pub const DRAWN_POINTER: &str = "DrawnPointer";

impl Spec {
    /// The chooser of one row's values: titled and led by the row's label
    /// and description, its tiles `tiles`, each `picture` big (its
    /// natural size), at most `columns` a line, stills, a note in two
    /// lines at most.
    pub fn of_row(
        row: &super::data::OptionDef,
        tiles: Vec<Tile>,
        picture: [f32; 2],
        columns: usize,
    ) -> Spec {
        Spec {
            title: row.label.clone(),
            lead: row.description.clone(),
            legend: String::new(),
            groups: vec![Group {
                id: row.id.clone(),
                heading: None,
                chosen: row.index,
            }],
            tiles,
            picture,
            columns,
            live: Liveness::Stills,
            notes: 2,
            pointer: None,
        }
    }

    /// What tile `i` stands for: its row, and its key or else its name.
    fn stands_for(&self, i: usize) -> Option<[&str; 3]> {
        let t = self.tiles.get(i)?;
        let row = &self.groups.get(t.group)?.id;
        let name = t.key.is_empty().then_some(t.label.as_str());
        Some([row, &t.key, name.unwrap_or_default()])
    }

    /// The chooser with only the groups whose rows `keep` says (the start
    /// prompt's: the rows it shows); `None` where none is left.
    pub fn only_rows(mut self, keep: impl Fn(&str) -> bool) -> Option<Spec> {
        let kept: Vec<usize> = (0..self.groups.len())
            .filter(|&g| keep(&self.groups[g].id))
            .collect();
        if kept.is_empty() {
            return None;
        }
        if kept.len() == self.groups.len() {
            return Some(self);
        }
        self.tiles.retain(|t| kept.contains(&t.group));
        for t in &mut self.tiles {
            t.group = kept.iter().position(|&g| g == t.group).unwrap_or(0);
        }
        let mut groups: Vec<Group> = kept.iter().map(|&g| self.groups[g].clone()).collect();
        // One strip left: no heading over it.
        if let [one] = groups.as_mut_slice() {
            one.heading = None;
        }
        self.groups = groups;
        Some(self)
    }
}

/// Which tiles of a chooser move (stills elsewhere; stills everywhere
/// under reduced motion).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Liveness {
    /// Every tile a still.
    #[default]
    Stills,
    /// Every tile live, on one clock (Note colors: how the colors change
    /// through time is what the option is about).
    All,
    /// The focused tile live, the others stills (Arrows: the skin's beat
    /// and its receptors' pulse, as a preview of the one focused).
    Focused,
}

/// Where Options has it: the layout's size and zoom (Options' own,
/// `OptionsScreen::place`) and the panel the grid takes, the whole area
/// between the header and the footer (Options' field preview covered,
/// round CH3).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Area {
    pub screen: [f32; 2],
    pub zoom: f32,
    pub panel: [f32; 4],
    /// An upright phone's: two or three columns.
    pub upright: bool,
}

/// Where the chooser goes as Options lays itself out again (a resize, a
/// phone turned): Options keeps it current, an open chooser follows it.
#[derive(Clone, Default)]
pub struct ChooserArea(pub Rc<Cell<Area>>);

impl std::fmt::Debug for ChooserArea {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.get().fmt(f)
    }
}

impl PartialEq for ChooserArea {
    fn eq(&self, o: &ChooserArea) -> bool {
        Rc::ptr_eq(&self.0, &o.0)
    }
}

/// Row `id` set to `value` (a pick).
pub type ChoosePick = Rc<dyn Fn(&str, usize, &mut Cx)>;

/// The chooser's content again, as the settings are now (after a pick in
/// a chooser that stays open: the other strips' tiles drawn with it).
pub type RespecFn = Rc<dyn Fn() -> Option<Spec>>;

/// What the chooser asks of its shell.
#[derive(Clone)]
pub struct Host {
    pub pick: ChoosePick,
    pub respec: RespecFn,
    /// What plays while a tile shows (round PX-B), told the focused
    /// tile's row and value as the chooser opens ([`ChooserDialog::sound_now`],
    /// inside the press that opened it) and as the focus moves (inside its
    /// press), and `None` as it closes, however it closes; `None`: the
    /// tiles play nothing (`options_shell::tile_sound`).
    pub sound: Option<SoundFn>,
    /// The second of the sound heard now for the row named, which the
    /// live tiles follow (round PX-D: the picture follows the audio
    /// clock); `None` (or `None` from it): the screens' clock.
    pub clock: Option<ClockFn>,
}

/// The second of a row's sound heard now ([`Host::clock`]).
pub type ClockFn = Rc<dyn Fn(&str) -> Option<f64>>;

/// A chooser's sound: the focused tile's row and value, or `None` once it
/// has closed.
pub type SoundFn = Rc<dyn Fn(Option<(&str, usize)>, &mut Cx)>;

/// Which choosers stay open after a pick, with Done in Close's place
/// (the maintainer tries it live, 2026-11-29; the one line to flip).
const STAYS_OPEN: StaysOpen = StaysOpen::WithStrips;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
enum StaysOpen {
    /// Every pick closes the chooser.
    Never,
    /// A chooser of two strips or more (Behind the arrows, Touch
    /// controls) stays open: each pick applied at once, Done (or Back)
    /// closing it; one of a single strip closes on its pick.
    WithStrips,
    /// Every chooser stays open until Done.
    Always,
}

/// Whether a pick leaves a chooser of `spec` open ([`STAYS_OPEN`]).
pub fn stays_open(spec: &Spec) -> bool {
    match STAYS_OPEN {
        StaysOpen::Never => false,
        StaysOpen::WithStrips => spec.groups.len() > 1,
        StaysOpen::Always => true,
    }
}

/// Room inside the panel (a dial's too).
pub(super) const PAD: f32 = 20.0;
const TITLE: f32 = 64.0;
const LEAD: f32 = 20.0;
const HEADING: f32 = 30.0;
const GAP: f32 = 14.0;
/// Under a tile's picture: its name and its note.
const LABEL: f32 = 42.0;
/// A note's size and a second line's room.
const NOTE: f32 = 12.0;
const NOTE_LINE: f32 = 16.0;

/// The layer's name among the screens.
pub const NAME: &str = "chooser";

/// The frame a chooser and a dial ([`super::dial::DialDialog`]) share in
/// `area`: the screen dimmed around the panel, the panel on a solid
/// ground, its title, its Close button (worded `close`: Close, or Done)
/// and its lead in `most` lines at most, the last cut with "…". The
/// parts, and where the content goes under the lead.
pub(super) fn frame_parts(
    env: &Env,
    area: &Area,
    title: &str,
    close: &str,
    lead: &str,
    most: usize,
) -> (Vec<Actor>, f32) {
    let Area {
        screen,
        panel: [x, y, w, h],
        ..
    } = *area;
    let mut children = Vec::new();
    // The screen dimmed around the panel.
    let dim = [0.0, 0.0, 0.0, 0.55];
    let [sw, sh] = screen;
    children.push(quad_at("Dim", [sw, sh], dim, [sw / 2.0, sh / 2.0]));
    // A solid ground under the panel: it covers Options' rows and
    // preview whole, which would show through its glass.
    let mut ground = quad_at(
        "Panel.Ground",
        [w - 2.0, h - 2.0],
        env.color("Ground"),
        [x + w / 2.0, y + h / 2.0],
    );
    call(&mut ground, "cornerradius", &[10.0]);
    children.push(ground);
    children.push(env.component(
        "Dialog",
        "Panel",
        &look::Spec::new([w, h], ""),
        "Panel",
        [x, y],
    ));
    let mut title = env.text("Title", title, 18.0, 700, "Text");
    look::ellipsized(&mut title, w - 2.0 * PAD - 120.0);
    children.push(left(title, x + PAD, y + 30.0));
    let cw = look::mono_width(close, 14.0) + 28.0;
    children.push(super::dialog::button(
        env,
        "Close",
        close,
        [x + w - PAD - cw / 2.0, y + 30.0],
        cw,
        "Button",
    ));
    let mut top = y + TITLE - 8.0;
    let lines = super::dialog::wrap_lines_at_most(lead, w - 2.0 * PAD, 13.0, most);
    for (i, l) in lines.iter().enumerate() {
        let mut lead = env.text(&format!("Lead{i}"), l, 13.0, 400, "Muted");
        look::ellipsized(&mut lead, w - 2.0 * PAD);
        children.push(left(lead, x + PAD, top + LEAD / 2.0));
        top += LEAD;
    }
    (children, top)
}

/// Whether `input` closes a chooser or a dial without a change: Back, a
/// press outside it, a tap on the dimmed screen around it.
pub(super) fn dismisses(input: &Input) -> bool {
    match input {
        Input::Menu {
            action: MenuAction::Back,
            ..
        }
        | Input::Outside => true,
        Input::Pointer {
            target: Some(t),
            gesture: Gesture::Tap,
            ..
        } => t.name.starts_with("Dim"),
        _ => false,
    }
}

/// Whether message `m` says the device is new (desktop's recovery, the
/// web's new canvas): the pictures the painter had are gone.
pub(super) fn new_device(m: &Message) -> bool {
    matches!(m.name.as_str(), DEVICE_RECOVERED | DEVICE_CHANGED)
}

/// Where Options says a chooser or a dial goes now ([`ChooserArea`]),
/// where that is not `area` any more.
pub(super) fn moved(follow: Option<&ChooserArea>, area: &Area) -> Option<Area> {
    follow.map(|a| a.0.get()).filter(|a| a != area)
}

/// Options uncovered: the debug state's chooser gone, and its dial with
/// it where `dial`.
pub(super) fn uncover(env: &Env, dial: bool) {
    let mut st = env.state.borrow_mut();
    st.chooser = None;
    if dial {
        st.dial = None;
    }
}

/// [`uncover`] as a dialog that never closed is dropped (a `surface`
/// closing it, its page gone), where the state is free.
pub(super) fn uncover_dropped(env: &Env, dial: bool) {
    if let Ok(mut st) = env.state.try_borrow_mut() {
        st.chooser = None;
        if dial {
            st.dial = None;
        }
    }
}

/// A tile's place in the grid's frame, its group's heading's above it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Place {
    /// Its middle, the picture's size, and how wide it is (its picture,
    /// or wider for its words where the room is short).
    at: [f32; 2],
    picture: [f32; 2],
    width: f32,
    row: usize,
    col: usize,
}

pub struct ChooserDialog {
    env: Env,
    spec: Spec,
    area: Area,
    host: Host,
    /// The stills asked for, and those the shell drew so far.
    stills: Stills,
    /// The tiles whose picture is in, and which show their live frames.
    shown: Vec<bool>,
    live_shown: Vec<bool>,
    places: Vec<Place>,
    /// Where each group's heading goes.
    headings: Vec<f32>,
    /// The grid's height, its room and its scroll.
    height: f32,
    room: f32,
    scroll: f32,
    /// The tile focused.
    focus: usize,
    /// Under a tile's picture: its name and its note (two lines of a
    /// note where one needs them: an On/Off tile's meaning).
    label_h: f32,
    done: bool,
    /// A pick made its rows again: the rows sent for it are not made a
    /// second time ([`ChooserDialog::follow_rows`]).
    respecced: bool,
    /// Alive while the dialog is: its stills' owner ([`Stills::owner`]).
    alive: Rc<()>,
    /// Where Options says it goes now, followed ([`ChooserArea`]).
    follow: Option<ChooserArea>,
    /// Reduced motion as the tiles were last asked for.
    reduced: bool,
    /// Set by what the chooser was opened over to close it (the start
    /// prompt's play starting: a chooser never stays over its loading).
    dismiss: Option<Rc<Cell<bool>>>,
    /// The chooser's clock when it opened: a moving tile's motion runs
    /// from it.
    opened: Option<f64>,
    /// Where it previews the pointer ([`Spec::pointer`]): the tile the
    /// mouse is in, and whether it is on the picture's button
    /// ([`POINTER_BUTTON`], round PX-L).
    pointed: Option<(usize, bool)>,
}

#[cfg(test)]
thread_local! {
    /// How many times a chooser told the debug state what it is, on this
    /// thread, for the tests that count them.
    pub(crate) static PUBLISHED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// However the dialog goes (its own Back, a `surface` closing it, its
/// page dropped), Options is uncovered: the debug state's chooser goes
/// with it (its tiles go with [`ChooserDialog::alive`]).
impl Drop for ChooserDialog {
    fn drop(&mut self) {
        if !self.done {
            uncover_dropped(&self.env, false);
        }
    }
}

impl ChooserDialog {
    pub fn new(env: Env, spec: Spec, area: Area, host: Host) -> ChooserDialog {
        let focus = spec
            .tiles
            .iter()
            .position(|t| {
                spec.groups
                    .get(t.group)
                    .is_some_and(|g| g.chosen == t.value)
            })
            .unwrap_or(0);
        let n = spec.tiles.len();
        let alive = Rc::new(());
        let reduced = env.reduced();
        ChooserDialog {
            env,
            spec,
            area,
            host,
            stills: Stills {
                owner: Rc::downgrade(&alive),
                ..Stills::default()
            },
            shown: vec![false; n],
            live_shown: vec![false; n],
            places: Vec::new(),
            headings: Vec::new(),
            height: 0.0,
            room: 0.0,
            scroll: 0.0,
            focus,
            label_h: LABEL,
            done: false,
            respecced: false,
            alive,
            follow: None,
            reduced,
            dismiss: None,
            opened: None,
            pointed: None,
        }
    }

    /// Closed, as by Back, once `flag` is set (by what it was opened over).
    pub fn dismissed_by(mut self, flag: Rc<Cell<bool>>) -> ChooserDialog {
        self.dismiss = Some(flag);
        self
    }

    /// Focused on tile `i` as it opens (a card's lists and actions: its
    /// lit button, none of them chosen).
    pub fn focusing(mut self, i: usize) -> ChooserDialog {
        if i < self.spec.tiles.len() {
            self.focus = i;
        }
        self
    }

    /// Laid out again where `area` says, as it changes.
    pub fn following(mut self, area: ChooserArea) -> ChooserDialog {
        self.area = area.0.get();
        self.follow = Some(area);
        self
    }

    /// Its frame's parts (its title, its close, its lead and legend) and
    /// its tiles laid out under them: the parts, the grid's top and its
    /// width.
    fn frame_and_grid(&mut self) -> (Vec<Actor>, f32, f32) {
        let env = self.env.clone();
        let Area {
            panel: [x, y, w, h],
            ..
        } = self.area;
        // Done where each pick is applied as it is made and the chooser
        // stays open; Close where a pick closes it.
        let close = if stays_open(&self.spec) {
            common::done()
        } else {
            common::close()
        };
        // As many lines of its lead as it needs where the panel is tall
        // (four at most), one where it is short.
        let most = if h < 360.0 {
            1
        } else if h < 520.0 {
            2
        } else {
            4
        };
        let (mut children, mut top) = frame_parts(
            &env,
            &self.area,
            &self.spec.title,
            &close,
            &self.spec.lead,
            most,
        );
        if !self.spec.legend.is_empty() {
            let mut legend = env.text("Legend", &self.spec.legend, 13.0, 600, "Secondary");
            look::ellipsized(&mut legend, w - 2.0 * PAD);
            children.push(left(legend, x + PAD, top + LEAD / 2.0));
            top += LEAD;
        }
        top += 10.0;
        let gw = w - 2.0 * PAD;
        self.room = (y + h - PAD / 2.0 - top).max(1.0);
        self.lay_out(gw, self.room);
        (children, top, gw)
    }

    /// The stills a chooser of `spec` asks for where Settings opens it
    /// over `area` at device scale `scale` (round PL: drawn ahead under
    /// the keys its own requests have, its live tiles' first frames as
    /// stills), the focused tile's first; nothing shown, nothing asked.
    pub fn planned(env: &Env, spec: Spec, area: Area, scale: f32) -> Vec<Still> {
        let host = Host {
            pick: Rc::new(|_: &str, _: usize, _: &mut Cx| {}),
            respec: Rc::new(|| None),
            sound: None,
            clock: None,
        };
        let mut d = ChooserDialog::new(env.clone(), spec, area, host);
        d.frame_and_grid();
        d.requests(area.zoom * scale, false)
    }

    /// The stills of the tiles laid out, at `k` pixels a point, the
    /// focused one first, then in order (`live`: those that move asked
    /// as live tiles).
    fn requests(&self, k: f32, live: bool) -> Vec<Still> {
        let mut stills = Vec::new();
        let order = std::iter::once(self.focus)
            .chain((0..self.spec.tiles.len()).filter(|&i| i != self.focus));
        for i in order {
            if let Picture::Still(still) = &self.spec.tiles[i].picture
                && let Some(p) = self.places.get(i)
            {
                let live = live && self.is_live(i) && !matches!(still.subject, Subject::Field);
                stills.push(StillPicture::request(
                    (**still).clone(),
                    self.source(i),
                    px(p.picture, k),
                    live,
                ));
            }
        }
        stills
    }

    /// The tiles' places in a grid `w` wide over `room`: as many columns
    /// as fit (two or three upright, the spec's most at most), the
    /// pictures shrunk to fit that many and a row to fit the room; each
    /// group on rows of its own under its heading.
    fn lay_out(&mut self, w: f32, room: f32) {
        let [pw, ph] = self.spec.picture;
        // A strip's heading over its first row: a row shows whole with it
        // (never a heading scrolled half out over the lead; round PX-G).
        let headed = self.spec.groups.len() > 1 || self.spec.groups.iter().any(|g| g.heading.is_some());
        let room = room - if headed { HEADING } else { 0.0 };
        // How tall a tile may be, with what is drawn around it.
        let tall = room - 12.0;
        // Columns as many as fit once a row is short enough for the room
        // (a phone held sideways has more of them, smaller).
        let short = ((tall - LABEL) / ph).clamp(0.35, 1.0);
        let fit = (((w + GAP) / (pw * short + GAP)).floor() as usize).max(1);
        let most = match self.spec.columns {
            0 => usize::MAX,
            n => n,
        };
        let longest = (0..self.spec.groups.len())
            .map(|g| self.spec.tiles.iter().filter(|t| t.group == g).count())
            .max()
            .unwrap_or(1)
            .max(1);
        // Upright, two columns, or three where every choice then shows
        // side by side at once (no tile narrower than a hand's width).
        let cols = if self.area.upright {
            let three = longest == 3 && most >= 3 && (w - 2.0 * GAP) / 3.0 >= 110.0;
            if three { 3 } else { 2 }
        } else {
            fit
        };
        let cols = cols.min(most).min(longest).max(1);
        // As wide as the columns allow, and short enough that a row shows
        // whole in the room (a phone held sideways).
        let scale = ((w - GAP * (cols - 1) as f32) / cols as f32 / pw)
            .min((tall - LABEL) / ph)
            .clamp(0.35, 1.0);
        let mut picture = [(pw * scale).floor(), (ph * scale).floor()];
        let mut width = picture[0];
        let label_h = |lines: usize| LABEL + (lines - 1) as f32 * NOTE_LINE;
        // A note that needs more lines makes every tile's room for them,
        // as many as the spec allows.
        self.label_h = label_h(self.words(width).0);
        // Still taller than the room: its words as wide as they need, up
        // to the column and the picture's own width, on fewer lines, and
        // its picture as tall as they leave.
        if picture[1] + self.label_h > tall {
            let column = (w - GAP * (cols - 1) as f32) / cols as f32;
            let (lines, longest) = self.words(column.min(pw).floor().max(width));
            width = longest.max(width);
            self.label_h = label_h(lines);
            let scale = ((tall - self.label_h) / ph).clamp(0.1, scale);
            picture = [(pw * scale).floor(), (ph * scale).floor()];
        }
        let tile_h = picture[1] + self.label_h;
        let span = cols as f32 * width + (cols - 1) as f32 * GAP;
        let x0 = (w - span) / 2.0;
        let mut y = 0.0;
        let mut row = 0;
        self.places.clear();
        self.headings.clear();
        let multi = self.spec.groups.len() > 1;
        for g in 0..self.spec.groups.len() {
            if multi || self.spec.groups[g].heading.is_some() {
                self.headings.push(y);
                y += HEADING;
            } else {
                self.headings.push(y);
            }
            let tiles: Vec<usize> = (0..self.spec.tiles.len())
                .filter(|&i| self.spec.tiles[i].group == g)
                .collect();
            for (k, _) in tiles.iter().enumerate() {
                let (r, c) = (k / cols, k % cols);
                let at = [
                    x0 + c as f32 * (width + GAP) + width / 2.0,
                    y + r as f32 * (tile_h + GAP) + tile_h / 2.0,
                ];
                self.places.push(Place {
                    at,
                    picture,
                    width,
                    row: row + r,
                    col: c,
                });
            }
            let rows = tiles.len().div_ceil(cols);
            row += rows;
            y += rows as f32 * (tile_h + GAP);
        }
        self.height = (y - GAP).max(0.0);
    }

    /// The tiles' words in a tile `width` wide: how many lines the
    /// longest note takes (one at least, as many as the spec allows), and
    /// how wide a tile the widest line needs.
    fn words(&self, width: f32) -> (usize, f32) {
        let mut most = 1;
        let mut longest = 0.0f32;
        for t in &self.spec.tiles {
            let note = super::dialog::wrap_lines(&t.note, width - 8.0, NOTE);
            most = most.max(note.len());
            let note = note.iter().map(|l| look::mono_width(l, NOTE));
            longest = note.fold(longest.max(look::mono_width(&t.label, 14.0)), f32::max);
        }
        (
            most.min(self.spec.notes.max(1)),
            (longest + 8.0).ceil().min(width),
        )
    }

    fn tile_name(i: usize) -> String {
        format!("Tile{i}")
    }

    fn tile_of(name: &str) -> Option<usize> {
        name.strip_prefix("Tile")?.parse().ok()
    }

    /// Tile `i`, its picture in where it is.
    fn tile(&self, i: usize, cx: &mut Cx) -> Actor {
        let env = &self.env;
        let t = &self.spec.tiles[i];
        let Place {
            at, picture, width, ..
        } = self.places[i];
        let [pw, ph] = picture;
        let h = ph + self.label_h;
        let chosen = self
            .spec
            .groups
            .get(t.group)
            .is_some_and(|g| g.chosen == t.value);
        let mut parts = Vec::new();
        // Its plate, which takes the tap; the chosen one ringed in the
        // accent.
        if chosen {
            let mut ring = quad("Chosen", [width + 8.0, h + 8.0], env.color("Accent"));
            call(&mut ring, "cornerradius", &[12.0]);
            parts.push(ring);
        }
        let mut plate = quad("Plate", [width + 4.0, h + 4.0], env.color("Plate2"));
        call(&mut plate, "cornerradius", &[10.0]);
        parts.push(plate);
        let top = -h / 2.0 + ph / 2.0;
        let mut ground = quad("Ground", [pw, ph], env.color("Preview"));
        call(&mut ground, "cornerradius", &[8.0]);
        call(&mut ground, "y", &[top]);
        parts.push(ground);
        match &t.picture {
            Picture::Drawn(draw) => {
                let mut p = draw(env, picture, cx);
                p.name = "Picture".into();
                // Kept to its picture (a drawing's trail never under the
                // tile's name).
                let mut clip = super::frame("PictureClip", vec![p]);
                clip.clip = Some([-pw / 2.0, -ph / 2.0, pw / 2.0, ph / 2.0]);
                call(&mut clip, "y", &[top]);
                parts.push(clip);
            }
            Picture::Moving(_) => parts.push(self.moving(i, cx)),
            Picture::Still(still) if self.shown[i] => {
                // Its live frames in the still's place once they come
                // (they are drawn over a clear ground: the still would
                // show through), the still again once it stops.
                let source = match self.live_shown[i] {
                    true => live_source(&self.source(i)),
                    false => self.source(i),
                };
                let (mut p, over) = still_drawn(
                    env,
                    &source,
                    picture,
                    pw.max(ph) * self.area.zoom,
                    8.0,
                    still.over.as_ref(),
                    cx,
                );
                call(&mut p, "y", &[top]);
                parts.push(p);
                let over = self.over_live(i, cx).or(over);
                if let Some(mut o) = over {
                    call(&mut o, "y", &[top]);
                    parts.push(o);
                }
            }
            Picture::Still(_) => {
                let mut wait = still_waiting(env, &m::chooser_drawing(), 12.0, pw - 16.0);
                call(&mut wait, "y", &[top]);
                parts.push(wait);
            }
        }
        let mut label = env.text(
            "Label",
            &t.label,
            14.0,
            if chosen { 700 } else { 600 },
            if chosen { "Text" } else { "Secondary" },
        );
        look::ellipsized(&mut label, width - 8.0);
        call(&mut label, "y", &[h / 2.0 - self.label_h + 14.0]);
        parts.push(label);
        if !t.note.is_empty() {
            // On as many lines as the tiles have room for.
            let most = 1 + ((self.label_h - LABEL) / NOTE_LINE).round() as usize;
            let size = if most > 1 { NOTE } else { 11.0 };
            let lines = super::dialog::wrap_lines_at_most(&t.note, width - 8.0, size, most);
            let shown = lines.len();
            for (j, l) in lines.iter().enumerate() {
                let mut note = env.text(&format!("Note{}", if j == 0 { String::new() } else { j.to_string() }), l, size, 400, "Muted");
                look::ellipsized(&mut note, width - 8.0);
                let y = h / 2.0 - 11.0 - (shown - 1 - j) as f32 * NOTE_LINE;
                call(&mut note, "y", &[y]);
                parts.push(note);
            }
        }
        let mut tile = frame(&Self::tile_name(i), parts);
        call(&mut tile, "xy", &at);
        tile
    }

    /// Moving tile `i`'s picture as it is now: where it is live, its
    /// motion from the chooser's opening on; else standing still.
    fn moving(&self, i: usize, cx: &mut Cx) -> Actor {
        let Picture::Moving(draw) = &self.spec.tiles[i].picture else {
            return Actor::new(Kind::Frame(Vec::new()));
        };
        let Place { picture, .. } = self.places[i];
        let h = picture[1] + self.label_h;
        let seconds = match (self.is_live(i), self.opened) {
            (true, Some(at)) => (cx.time() - at).max(0.0),
            _ => 0.0,
        };
        let mut p = draw(&self.env, picture, seconds, cx);
        p.name = "Picture".into();
        call(&mut p, "y", &[-h / 2.0 + picture[1] / 2.0]);
        if let Some((_, on_button)) = self.pointed.filter(|(t, _)| *t == i) {
            pointed_at(&mut p, on_button);
        }
        p
    }

    /// The tile the mouse is in, and whether on its picture's button, as
    /// `target` says; `None` where the chooser previews no pointer.
    fn pointed_by(&self, target: Option<&crate::hit::Target>) -> Option<(usize, bool)> {
        self.spec.pointer.as_ref()?;
        let t = target?;
        let i = t.chain.iter().find_map(|n| Self::tile_of(n))?;
        Some((i, t.within(POINTER_BUTTON)))
    }

    /// Still tile `i`'s over as it is now where its live frames show and
    /// it has one that follows them ([`StillPicture::over_live`]).
    fn over_live(&self, i: usize, cx: &mut Cx) -> Option<Actor> {
        let Picture::Still(still) = &self.spec.tiles[i].picture else {
            return None;
        };
        let draw = still.over_live.as_ref().filter(|_| self.live_shown[i] && self.is_live(i))?;
        let mut o = draw(&self.env, self.places[i].picture, cx.time(), cx);
        o.name = "Over".into();
        Some(o)
    }

    /// The live moving tiles drawn again as they are now, and what a live
    /// still shows over its frames (its sound's strip, a press's key).
    fn move_tiles(&self, root: &mut Actor, cx: &mut Cx) {
        for i in 0..self.spec.tiles.len() {
            // A live still's over that follows its frames (a press's key,
            // round PX-E), else what it shows of its sound (round PX-D).
            let fresh = match self.over_live(i, cx) {
                Some(o) => Some(o),
                None => match &self.spec.tiles[i].picture {
                    Picture::Still(still) if still.moves && self.shown[i] && self.is_live(i) => {
                        still.over.as_ref().map(|draw| {
                            let mut o = draw(&self.env, self.places[i].picture, cx);
                            o.name = "Over".into();
                            o
                        })
                    }
                    _ => None,
                },
            };
            if let Some(mut fresh) = fresh {
                let Place { picture, .. } = self.places[i];
                let h = picture[1] + self.label_h;
                call(&mut fresh, "y", &[-h / 2.0 + picture[1] / 2.0]);
                if let Some(t) = hit::find_mut(root, &Self::tile_name(i))
                    && let Some(o) = hit::find_mut(t, "Over")
                {
                    *o = fresh;
                }
                continue;
            }
            if matches!(self.spec.tiles[i].picture, Picture::Moving(_)) && self.is_live(i) {
                let fresh = self.moving(i, cx);
                if let Some(t) = hit::find_mut(root, &Self::tile_name(i))
                    && let Some(p) = hit::find_mut(t, "Picture")
                {
                    *p = fresh;
                }
            }
        }
    }

    /// Moving tile `i` drawn again, whole (its liveness changed).
    fn redraw_moving(&self, i: usize, root: &mut Actor, cx: &mut Cx) {
        if !matches!(
            self.spec.tiles.get(i).map(|t| &t.picture),
            Some(Picture::Moving(_))
        ) {
            return;
        }
        let fresh = self.tile(i, cx);
        if let Some(t) = hit::find_mut(root, &Self::tile_name(i)) {
            super::refill(t, fresh);
        }
    }

    /// The source of tile `i`'s still.
    fn source(&self, i: usize) -> String {
        let t = &self.spec.tiles[i];
        let id = self.spec.groups.get(t.group).map_or("", |g| g.id.as_str());
        format!("chooser-still/{id}/{}", t.value)
    }

    /// The grid, scrolled.
    fn grid(&self, cx: &mut Cx) -> Actor {
        let env = &self.env;
        let mut children = Vec::new();
        for (g, group) in self.spec.groups.iter().enumerate() {
            if let Some(h) = &group.heading {
                let t = look::tracked(env.text(&format!("Heading{g}"), h, 11.0, 600, "Faint"), 120);
                children.push(left(t, 0.0, self.headings[g] + HEADING / 2.0 - 2.0));
            }
        }
        for i in 0..self.spec.tiles.len() {
            children.push(self.tile(i, cx));
        }
        let mut grid = frame("Grid", children);
        call(&mut grid, "y", &[-self.scroll]);
        grid
    }

    /// Scrolls so tile `i` shows.
    fn reveal(&mut self, i: usize) {
        let Some(p) = self.places.get(i) else {
            return;
        };
        let half = (p.picture[1] + self.label_h) / 2.0 + 6.0;
        // A group's first row with its heading.
        let heading = self
            .places
            .iter()
            .position(|q| q.row == p.row)
            .is_some_and(|first| {
                self.spec.tiles[first].group != self.spec.tiles[first.saturating_sub(1)].group
                    || first == 0
            });
        let top = p.at[1] - half - if heading { HEADING } else { 0.0 };
        let bottom = p.at[1] + half;
        let max = (self.height - self.room).max(0.0);
        self.scroll = super::scroll_showing(self.scroll, top, bottom, self.room, max);
        // Taller than the room (the smallest tiles still): its top shows,
        // the heading whole, rather than its foot.
        if bottom - top > self.room {
            self.scroll = top.clamp(0.0, max);
        }
    }

    fn clamp_scroll(&mut self) {
        self.scroll = self.scroll.clamp(0.0, (self.height - self.room).max(0.0));
    }

    fn scroll_by(&mut self, dy: f32, root: &mut Actor) {
        self.scroll += dy;
        self.clamp_scroll();
        if let Some(g) = hit::find_mut(root, "Grid") {
            call(g, "y", &[-self.scroll]);
        }
    }

    /// Whether tile `i` is drawn live now: by the spec's [`Liveness`],
    /// never under reduced motion.
    fn is_live(&self, i: usize) -> bool {
        if self.env.reduced() || matches!(self.spec.tiles[i].picture, Picture::Drawn(_)) {
            return false;
        }
        match self.spec.live {
            Liveness::Stills => false,
            Liveness::All => true,
            Liveness::Focused => i == self.focus,
        }
    }

    /// The stills (and the live tiles) asked for: every still, those drawn
    /// already coming at once; asked again when the live tile moves.
    fn ask_stills(&mut self, cx: &mut Cx) {
        let k = self.area.zoom * cx.viewport().scale;
        let stills = self.requests(k, true);
        if stills.is_empty() || stills == self.stills.stills {
            return;
        }
        self.stills.stills = stills;
        self.stills.clock.set(cx.time());
        cx.request(UiRequest::Stills(self.stills.clone()));
    }

    /// The live tiles that are no longer live go back to their stills
    /// (built again), and the stills asked for again.
    fn relive(&mut self, root: &mut Actor, cx: &mut Cx) {
        for i in 0..self.spec.tiles.len() {
            if matches!(self.spec.tiles[i].picture, Picture::Moving(_)) {
                self.redraw_moving(i, root, cx);
                continue;
            }
            if self.live_shown[i] && !self.is_live(i) {
                self.live_shown[i] = false;
                let fresh = self.tile(i, cx);
                if let Some(t) = hit::find_mut(root, &Self::tile_name(i)) {
                    super::refill(t, fresh);
                }
            }
        }
        self.ask_stills(cx);
    }

    /// Tiles whose still (or first live frame) came since: their
    /// pictures in.
    fn fill_in(&mut self, root: &mut Actor, cx: &mut Cx) {
        // The live tiles' clock: where they play a sound, the second of it
        // heard (round PX-D: the picture follows the audio clock), else
        // the screens'.
        let row = self.spec.groups.first().map_or("", |g| g.id.as_str());
        let heard = self.host.clock.as_ref().and_then(|clock| clock(row));
        self.stills.clock.set(heard.unwrap_or_else(|| cx.time()));
        let drawn: Vec<usize> = {
            let d = self.stills.drawn.borrow();
            (0..self.spec.tiles.len())
                .filter(|&i| {
                    let still = !self.shown[i] && d.contains(&self.source(i));
                    let live = self.shown[i]
                        && !self.live_shown[i]
                        && self.is_live(i)
                        && d.contains(&live_source(&self.source(i)));
                    still || live
                })
                .collect()
        };
        if drawn.is_empty() {
            return;
        }
        for i in drawn {
            if self.shown[i] {
                self.live_shown[i] = true;
            }
            self.shown[i] = true;
            let fresh = self.tile(i, cx);
            if let Some(t) = hit::find_mut(root, &Self::tile_name(i)) {
                super::refill(t, fresh);
            }
        }
        self.publish();
    }

    /// The focus on tile `i`: where the focused tile is the live one, it
    /// moves with it; its sound plays.
    fn follow(&mut self, i: usize, root: &mut Actor, cx: &mut Cx) {
        if self.focus != i {
            self.focus = i;
            if self.spec.live == Liveness::Focused {
                self.relive(root, cx);
            }
            self.sound_now(cx);
        }
        self.publish();
    }

    /// The focused tile's sound played (inside the press that opened the
    /// chooser or moved its focus), where its host has one.
    pub fn sound_now(&self, cx: &mut Cx) {
        let (Some(sound), Some(t)) = (&self.host.sound, self.spec.tiles.get(self.focus)) else {
            return;
        };
        if let Some(g) = self.spec.groups.get(t.group) {
            sound(Some((&g.id, t.value)), cx);
        }
    }

    /// Leaves without a change: what is still to draw is given up.
    fn cancel(&mut self, cx: &mut Cx) {
        self.end(cx);
        cx.close(true);
    }

    fn end(&mut self, cx: &mut Cx) {
        if !self.done && !self.stills.stills.is_empty() {
            cx.request(UiRequest::Stills(Stills::default()));
        }
        if !self.done
            && let Some(sound) = &self.host.sound
        {
            sound(None, cx);
        }
        self.done = true;
        uncover(&self.env, false);
    }

    /// Tile `i` picked: its row set, the chooser closed.
    fn pick(&mut self, i: usize, root: &mut Actor, cx: &mut Cx) {
        let Some(t) = self.spec.tiles.get(i) else {
            return;
        };
        let Some(g) = self.spec.groups.get(t.group) else {
            return;
        };
        let (id, value) = (g.id.clone(), t.value);
        if !stays_open(&self.spec) {
            self.end(cx);
            (self.host.pick)(&id, value, cx);
            cx.close(false);
            return;
        }
        // Applied at once, the chooser open: its tiles drawn again with
        // the value (the other strips' stills show it), the picked one
        // marked and focused, found by its value (a strip may gain or
        // lose a tile: Behind the arrows shows a brightness only while it
        // is chosen).
        (self.host.pick)(&id, value, cx);
        let group = t.group;
        match (self.host.respec)() {
            Some(spec) => {
                self.spec = spec;
                self.respecced = true;
            }
            None => self.spec.groups[group].chosen = value,
        }
        let n = self.spec.tiles.len();
        let groups = &self.spec.groups;
        self.focus = self
            .spec
            .tiles
            .iter()
            .position(|t| t.value == value && groups.get(t.group).is_some_and(|g| g.id == id))
            .unwrap_or(i.min(n.saturating_sub(1)));
        self.shown = vec![false; n];
        self.live_shown = vec![false; n];
        self.stills = Stills {
            owner: Rc::downgrade(&self.alive),
            ..Stills::default()
        };
        *root = self.build(cx);
        super::finish_all(root);
        cx.focus(Self::tile_name(self.focus));
        self.publish();
    }

    /// The chooser's rows made again by its host: where a tile's name or
    /// note or the lead says something else now, or a tile stands for
    /// something else, the tiles taken as made and drawn again; else
    /// nothing. The focus stays on what it was on, wherever its tile is
    /// now (an output listed before it moves it on), and at its place
    /// where that tile went.
    fn follow_rows(&mut self, root: &mut Actor, cx: &mut Cx) {
        if std::mem::take(&mut self.respecced) {
            return;
        }
        let Some(spec) = (self.host.respec)() else {
            return;
        };
        let words = |s: &Spec| {
            let tile = |t: &Tile| format!("{:?}", [&t.label, &t.note, &t.key]);
            let tiles: Vec<String> = s.tiles.iter().map(tile).collect();
            (s.title.clone(), s.lead.clone(), tiles)
        };
        if words(&spec) == words(&self.spec) {
            return;
        }
        let was = self.spec.stands_for(self.focus);
        // Its own place first: two tiles may have one name.
        self.focus = (std::iter::once(self.focus).chain(0..spec.tiles.len()))
            .find(|&i| was.is_some() && spec.stands_for(i) == was)
            .unwrap_or(self.focus.min(spec.tiles.len().saturating_sub(1)));
        self.spec = spec;
        self.ask_afresh(root, cx);
    }

    /// Every tile without its picture and asked for again (a new device),
    /// the tree built again, the focus where it was.
    fn ask_afresh(&mut self, root: &mut Actor, cx: &mut Cx) {
        let n = self.spec.tiles.len();
        self.shown = vec![false; n];
        self.live_shown = vec![false; n];
        self.stills = Stills {
            owner: Rc::downgrade(&self.alive),
            ..Stills::default()
        };
        *root = self.build(cx);
        super::finish_all(root);
        cx.focus(Self::tile_name(self.focus));
        self.publish();
    }

    /// The tiles' neighbours: Left and Right along the row (on to the
    /// row before or after at its ends), Up and Down to the nearest in
    /// the row above or below, Up from the first row to Close.
    fn neighbours(&self) -> Vec<Focusable> {
        let n = self.places.len();
        let rows = self.places.iter().map(|p| p.row).max().map_or(0, |r| r + 1);
        let in_row =
            |r: usize| -> Vec<usize> { (0..n).filter(|&i| self.places[i].row == r).collect() };
        let nearest = |r: usize, col: usize| -> Option<String> {
            let row = in_row(r);
            let i = row
                .iter()
                .copied()
                .min_by_key(|&i| self.places[i].col.abs_diff(col))?;
            Some(Self::tile_name(i))
        };
        let mut v: Vec<Focusable> = (0..n)
            .map(|i| {
                let p = self.places[i];
                Focusable {
                    up: if p.row == 0 {
                        Some("Close".into())
                    } else {
                        nearest(p.row - 1, p.col)
                    },
                    down: (p.row + 1 < rows)
                        .then(|| nearest(p.row + 1, p.col))
                        .flatten(),
                    left: i.checked_sub(1).map(Self::tile_name),
                    right: (i + 1 < n).then(|| Self::tile_name(i + 1)),
                    ..Focusable::new(Self::tile_name(i))
                }
            })
            .collect();
        // The focused one first: focused as the chooser opens.
        if self.focus < v.len() {
            let f = v.remove(self.focus);
            v.insert(0, f);
        }
        let mut close = Focusable::new("Close");
        close.down = Some(Self::tile_name(self.focus.min(n.saturating_sub(1))));
        v.push(close);
        v
    }

    /// The debug state's chooser, as it is now: told at every change of
    /// what it says (a tile drawn or gone live, the focus, a pick, a new
    /// layout), never in between.
    fn publish(&self) {
        let mut st = self.env.state.borrow_mut();
        if self.done {
            return;
        }
        #[cfg(test)]
        PUBLISHED.set(PUBLISHED.get() + 1);
        st.chooser = Some(super::ChooserState {
            rows: self.spec.groups.iter().map(|g| g.id.clone()).collect(),
            tiles: self.spec.tiles.iter().map(|t| t.label.clone()).collect(),
            focus: self.focus,
            drawn: self
                .shown
                .iter()
                .zip(&self.spec.tiles)
                .filter(|(s, t)| **s || !matches!(t.picture, Picture::Still(_)))
                .count(),
            stills: self
                .spec
                .tiles
                .iter()
                .filter(|t| matches!(t.picture, Picture::Still(_)))
                .count(),
            live: self.live_shown.iter().filter(|l| **l).count()
                + (0..self.spec.tiles.len())
                    .filter(|&i| {
                        matches!(self.spec.tiles[i].picture, Picture::Moving(_)) && self.is_live(i)
                    })
                    .count(),
        });
    }
}

/// A picture previewing the pointer while the pointer itself is in its
/// tile (round PX-L): its drawn pointers hidden
/// ([`DRAWN_POINTER`]), its button lit only
/// where the pointer is on it, as a button under the mouse is.
fn pointed_at(picture: &mut Actor, on_button: bool) {
    fn walk(a: &mut Actor, on_button: bool) {
        if a.name.starts_with(DRAWN_POINTER) {
            a.visible = false;
            return;
        }
        if a.name == POINTER_BUTTON {
            crate::widgets::play(a, if on_button { "GainFocus" } else { "LoseFocus" });
            a.finish_tweening();
            return;
        }
        for c in a.children_mut() {
            walk(c, on_button);
        }
    }
    walk(picture, on_button);
}

impl Screen for ChooserDialog {
    /// Closed by anything but itself (a surface, its owner leaving): as
    /// its own Back ends it, its sound stopped and the volume put back
    /// (review 3, settings-sound-motion F1).
    fn closing(&mut self, cx: &mut Cx) {
        if !self.done {
            self.end(cx);
        }
    }

    fn presentation(&self) -> Option<crate::look::Presentation<'_>> {
        Some(self.env.presentation())
    }

    fn pointer_preview(&self, target: &crate::hit::Target) -> Option<crate::cursor::Preview> {
        let pointer = self.spec.pointer.as_ref()?;
        let i = target.chain.iter().find_map(|n| Self::tile_of(n))?;
        let tile = self.spec.tiles.get(i)?;
        Some(pointer(tile.value))
    }

    /// Where the chooser previews a pointer (round PX-L): over a tile's
    /// button the form the pointer takes over anything pressable, else
    /// in the tile its plain form (the tile is pressed as before: a press
    /// on the button picks it as a press beside it does).
    fn cursor(&self, target: &crate::hit::Target) -> Option<crate::request::Cursor> {
        let (_, on_button) = self.pointed_by(Some(target))?;
        Some(if on_button {
            crate::request::Cursor::Pointer
        } else {
            crate::request::Cursor::Default
        })
    }

    fn name(&self) -> &str {
        NAME
    }

    fn build(&mut self, cx: &mut Cx) -> Actor {
        self.opened.get_or_insert(cx.time());
        let Area {
            zoom,
            panel: [x, ..],
            ..
        } = self.area;
        let (mut children, top, gw) = self.frame_and_grid();
        self.reveal(self.focus);
        let grid = self.grid(cx);
        let mut clip = frame("GridClip", vec![grid]);
        // Room for the focused tile's ring, a little out of the grid.
        clip.clip = Some([-8.0, -8.0, gw + 8.0, self.room + 8.0]);
        call(&mut clip, "xy", &[x + PAD, top]);
        children.push(clip);
        let mut root = super::dialog::dialog_root(children);
        if zoom != 1.0 {
            call(&mut root, "zoom", &[zoom]);
        }
        self.ask_stills(cx);
        self.publish();
        root
    }

    fn animating(&self) -> bool {
        // Frames go on while stills are still to come and while tiles
        // are live.
        !self.done
            && (0..self.spec.tiles.len()).any(|i| match self.spec.tiles[i].picture {
                Picture::Still(_) => !self.shown[i] || self.is_live(i),
                Picture::Moving(_) => self.is_live(i),
                Picture::Drawn(_) => false,
            })
    }

    fn update(&mut self, _dt: f32, root: &mut Actor, cx: &mut Cx) {
        // Closed by what it was opened over (the play starting).
        if self.dismiss.as_ref().is_some_and(|d| d.get()) && !self.done {
            self.cancel(cx);
            return;
        }
        self.opened.get_or_insert(cx.time());
        // Options laid out again (a resize, a phone turned): so is the
        // chooser, its stills asked at their new sizes.
        if let Some(area) = moved(self.follow.as_ref(), &self.area)
            && !self.done
        {
            self.area = area;
            *root = self.build(cx);
            super::finish_all(root);
            cx.focus(Self::tile_name(self.focus));
        }
        // Reduced motion turned on or off: the live tiles follow at once.
        if self.env.reduced() != self.reduced && !self.done {
            self.reduced = self.env.reduced();
            self.relive(root, cx);
            self.publish();
        }
        self.fill_in(root, cx);
        self.move_tiles(root, cx);
    }

    fn focusables(&self) -> Vec<Focusable> {
        self.neighbours()
    }

    fn message(&mut self, m: &Message, root: &mut Actor, cx: &mut Cx) {
        // A new device (desktop's recovery, the web's new canvas): the
        // pictures the painter had are gone, every tile asked again.
        if new_device(m) && !self.done {
            self.ask_afresh(root, cx);
        }
        // Settings' rows changed under it (round PX-M: the system's
        // reduced motion, which As the system names): its words made
        // again, and its tiles where they say something else now.
        if m.name == super::options::OPTIONS_CHANGED && !self.done {
            self.follow_rows(root, cx);
        }
    }

    fn input(&mut self, input: &Input, root: &mut Actor, cx: &mut Cx) -> Handled {
        match input {
            // The mouse in a tile that previews the pointer, or on its
            // button (round PX-L): the tiles it left and came to drawn
            // again, its drawn pointers hidden while the pointer itself
            // is there.
            Input::Hover { target } if self.spec.pointer.is_some() => {
                let now = self.pointed_by(target.as_ref());
                if now != self.pointed && !self.done {
                    let before = std::mem::replace(&mut self.pointed, now);
                    for i in [before, now].into_iter().flatten().map(|(i, _)| i) {
                        self.redraw_moving(i, root, cx);
                    }
                }
                Handled::No
            }
            Input::Activate { name } if name == "Close" => {
                self.cancel(cx);
                Handled::Yes
            }
            Input::Activate { name } => match Self::tile_of(name) {
                Some(i) => {
                    self.pick(i, root, cx);
                    Handled::Yes
                }
                None => Handled::No,
            },
            input if dismisses(input) => {
                self.cancel(cx);
                Handled::Yes
            }
            Input::Menu {
                action: action @ (MenuAction::Previous | MenuAction::Next),
                ..
            } => {
                let n = self.spec.tiles.len().max(1);
                let at = cx.focused().and_then(Self::tile_of).unwrap_or(self.focus);
                let to = if *action == MenuAction::Previous {
                    (at + n - 1) % n
                } else {
                    (at + 1) % n
                };
                cx.focus(Self::tile_name(to));
                Handled::Yes
            }
            Input::Focus { to: Some(to), .. } => {
                if let Some(i) = Self::tile_of(to) {
                    let before = self.scroll;
                    self.reveal(i);
                    if self.scroll != before
                        && let Some(g) = hit::find_mut(root, "Grid")
                    {
                        call(g, "y", &[-self.scroll]);
                    }
                    self.follow(i, root, cx);
                }
                Handled::No
            }
            Input::Wheel {
                target: Some(t),
                delta,
                ..
            } if t.within("GridClip") => {
                self.scroll_by(delta[1] / self.area.zoom.max(0.01), root);
                Handled::Yes
            }
            Input::Pointer {
                target: Some(t),
                gesture: Gesture::Drag { delta },
                ..
            } if t.within("GridClip") => {
                self.scroll_by(-delta[1] / self.area.zoom.max(0.01), root);
                Handled::Yes
            }
            _ => Handled::No,
        }
    }
}
