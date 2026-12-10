//! The play history screen (round HS, `docs/plans/play-history.md`,
//! "The history screen"): every kept play of every song, newest first, a
//! heading a day ([`crate::state::history::list`]); a search over the
//! songs' titles and artists and three switches over the list (these
//! rules only, bests only, quits and autoplay hidden), kept for the
//! session in memory ([`kept_filters`]), never in the settings; the chosen
//! play's actions under the list: its results, its replay, its song in
//! song select, Remove (pressed twice, as the per-chart list's), and for
//! a play whose song a song source found and the library does not keep,
//! Play, which asks the source again (desktop's).
//!
//! The shells hand it a [`HistorySource`]: the plays, the library's songs
//! as the list names them, the time zone, what a source can do now, and
//! what each action does ([`HistoryCall`]).

use std::rc::Rc;

use ddi_actor::{Actor, Kind};
use ddi_engine::MenuInput as HintAction;
use ddi_l10n::UiText;
use ddi_l10n::msg::{common, history as msg};
use serde::Serialize;

use super::{Edge, Env, FooterHint, frame, ground, header, left};
use crate::hit;
use crate::look::{self, Spec, call};
use crate::message::Message;
use crate::nav::{Focusable, MenuAction};
use crate::request::{EnterKey, InputHints, InputMode};
use crate::screen::{Cx, Handled, Input, Screen, TextChange};
use crate::state::history::list::{
    DayName, Filters, Found, Item, KnownSong, PlayList, Row, SongIndex, day_count, day_name, day_text,
    local_day,
};
use crate::state::history::{PlayOrigin, Plays};
use crate::state::settings::Settings;
use crate::widgets::field::{FieldEvent, SearchField};
use crate::widgets::list::{ItemKind, List, ListConfig, ListEvent, ListModel, ListStyle};
use crate::widgets::{part, set_image, set_text};

/// The list's model over the screen's parts (borrowed apart).
macro_rules! model {
    ($s:expr) => {
        Model {
            items: &$s.items,
            data: &$s.data,
            found: &*$s.source.found,
            source_name: &*$s.source.source_name,
            today: $s.today,
            songs_failed: $s.read.songs == SongsRead::Failed,
        }
    };
}
/// What the screen asks of its shell.
#[derive(Clone, Debug, PartialEq)]
pub enum HistoryCall {
    /// The play's results screen.
    Results(String),
    /// The play's replay.
    Watch(String),
    /// Song select on the play's song and chart (its place in the song),
    /// its pack open and its style chosen.
    GoToSong {
        song: String,
        chart: usize,
        pack: Option<String>,
        style: String,
    },
    /// The play's song fetched again from the source that found it.
    Play { id: String, origin: PlayOrigin },
    /// The play forgotten (the second press of Remove).
    Remove(String),
    /// Back: the screen leaves.
    Leave,
}

/// A shell's answer to a [`HistoryCall`]; `true` where it took it
/// (`Leave` otherwise closes the screen).
pub type HistoryShell = Rc<dyn Fn(HistoryCall, &mut Cx) -> bool>;

/// Whether the library's songs, which name the plays, are in
/// ([`HistorySource::songs_read`]): until they are, the plays are not
/// listed (none would be named); where they could not be read, a play
/// they would name says so, never that its song is gone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SongsRead {
    Reading,
    In,
    Failed,
}

/// Whether the source that found a song can be asked for it now.
pub type FoundFn = Rc<dyn Fn(&PlayOrigin) -> Option<Found>>;

/// Where the screen reads its plays from.
#[derive(Clone)]
pub struct HistorySource {
    pub plays: Rc<Plays>,
    /// A number that changes when the library's songs do (read each
    /// frame, so cheap).
    pub library: Rc<dyn Fn() -> u64>,
    /// The library's songs as the list names them
    /// (`crate::state::select_view::history_songs`).
    pub songs: Rc<dyn Fn() -> Vec<KnownSong>>,
    /// Whether those songs are in (read each frame, so cheap; the web
    /// reads its library after the screen opens).
    pub songs_read: Rc<dyn Fn() -> SongsRead>,
    /// Minutes east of UTC at a time (ms since the epoch).
    pub tz: Rc<dyn Fn(f64) -> i32>,
    /// The wall clock, ms since the epoch: which day is today, for the
    /// headings' "Today" and "Yesterday" (NaN, as [`HistorySource::new`]
    /// gives it: no clock, every day its date).
    pub now: Rc<dyn Fn() -> f64>,
    /// Whether the source that found a song can be asked for it now
    /// (`None`: the shell has no sources: the web).
    pub found: FoundFn,
    /// A source's name as the player knows it (data where it is a
    /// plugin's own).
    pub source_name: Rc<dyn Fn(&str) -> String>,
    pub shell: HistoryShell,
}

impl HistorySource {
    /// A source over `plays` and the songs `songs` gives, in UTC, with
    /// no song sources and `shell`'s actions (tests and the web start
    /// from it).
    pub fn new(
        plays: Rc<Plays>,
        songs: Rc<dyn Fn() -> Vec<KnownSong>>,
        shell: HistoryShell,
    ) -> HistorySource {
        HistorySource {
            plays,
            library: Rc::new(|| 0),
            songs,
            songs_read: Rc::new(|| SongsRead::In),
            tz: Rc::new(|_| 0),
            now: Rc::new(|| f64::NAN),
            found: Rc::new(|_| None),
            source_name: Rc::new(|s| s.to_string()),
            shell,
        }
    }
}

/// What the screen shows, for tests and the web's `__DDI_DEBUG.ui.theme.history`.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct HistoryView {
    /// The lines listed (the first [`VIEW_LINES`]): a day's heading as
    /// `# <day> · <count>`, a play as `id|time|title|chart|grade score
    /// lamp|marks`.
    pub lines: Vec<String>,
    /// Plays listed, and kept.
    pub listed: usize,
    pub kept: usize,
    /// The chosen play's id.
    pub selected: Option<String>,
    /// The chosen play's actions, by their buttons' names.
    pub actions: Vec<String>,
    /// Remove pressed once.
    pub armed: bool,
    /// The search and the switches (these rules, bests, quits hidden).
    pub search: String,
    pub switches: [bool; 3],
    /// The sentence in the list's place, or under it.
    pub sentence: Option<String>,
    /// The list's scroll (virtual pixels, 0 at its top).
    pub scroll: f64,
}

/// How many lines [`HistoryView::lines`] holds at most.
pub const VIEW_LINES: usize = 200;

/// The More menu's pick.
const MORE: &str = "HistoryMore";

/// A switch: its button, its label and the filter it flips.
struct Switch {
    name: &'static str,
    label: fn() -> UiText,
    on: fn(&Filters) -> bool,
    flip: fn(&mut Filters),
}

/// The switches, in order.
const SWITCHES: [Switch; 3] = [
    Switch {
        name: "Filter.Rules",
        label: msg::filter_rules,
        on: |f| f.this_ruleset,
        flip: |f| f.this_ruleset ^= true,
    },
    Switch {
        name: "Filter.Bests",
        label: msg::filter_bests,
        on: |f| f.bests,
        flip: |f| f.bests ^= true,
    },
    Switch {
        name: "Filter.Quits",
        label: msg::filter_quits,
        on: |f| f.hide_quits,
        flip: |f| f.hide_quits ^= true,
    },
];

/// A row's height, and a day's heading's.
const ROW: f32 = 54.0;
const DAY: f32 = 34.0;

/// The actions' buttons, by name, in order.
const ACTIONS: [&str; 5] = ["Results", "Watch", "GoTo", "Play", "Remove"];

thread_local! {
    /// The search and switches and the play chosen, kept for the session
    /// (round VF: in memory, beside any theme: the web builds each page's
    /// screens on a theme of their own, desktop keeps one for the run).
    static KEPT: std::cell::RefCell<(Filters, Option<String>)> = std::cell::RefCell::default();
}

/// The search and switches the history screen opens with: those last
/// set this session.
pub fn kept_filters() -> Filters {
    KEPT.with_borrow(|k| k.0.clone())
}

/// Keeps `filters` for the session ([`kept_filters`]).
pub fn keep_filters(filters: Filters) {
    KEPT.with_borrow_mut(|k| k.0 = filters);
}

/// The play chosen whose Results or replay the screen opened, kept for
/// the screen opened anew after them (the web's next page); `None` once
/// left by Back.
fn keep_chosen(id: Option<String>) {
    KEPT.with_borrow_mut(|k| k.1 = id);
}

fn take_chosen() -> Option<String> {
    KEPT.with_borrow_mut(|k| k.1.take())
}

pub struct HistoryScreen {
    env: Env,
    source: HistorySource,
    data: PlayList,
    /// The plays' and the library's generations the list was made at.
    seen: Option<(u64, u64)>,
    /// What was read when it was made (`Read::ready`: the plays and the
    /// songs naming them in).
    read: Read,
    /// The songs the list names its plays from, and the library's
    /// generation, what was read of it and the settings they were named
    /// under: named again only where one of those changed.
    index: Option<(u64, SongsRead, Settings, Rc<SongIndex>)>,
    items: Vec<Item>,
    filters: Filters,
    list: List,
    search: SearchField,
    typing: bool,
    screen: [f32; 2],
    zoom: f32,
    compact: bool,
    /// `[x, y, w, h]` of the list.
    list_rect: [f32; 4],
    /// Where the switches' and the actions' rows start, and their room.
    strip: [f32; 3],
    actions_at: [f32; 3],
    /// The chosen play's row.
    row: Option<Row>,
    armed: bool,
    live: super::Live,
    /// Today by the source's clock, in the player's time (`None`: no
    /// clock), and the time since it was last read.
    today: Option<i64>,
    since_today: f32,
    /// Whether the player has pressed anything here: until then, plays
    /// read after the screen opened (the web's) take the focus to the
    /// list, which the screen opens on.
    pressed: bool,
    /// The list's scroll the view was last published at by `update`: a
    /// change (a key's move easing, the wheel, a drag) publishes it again.
    published_scroll: f64,
    /// TESTS ONLY: how many times the whole view was published.
    #[cfg(test)]
    published: Rc<std::cell::Cell<usize>>,
}

impl HistoryScreen {
    pub fn new(env: Env, source: HistorySource) -> HistoryScreen {
        let filters = kept_filters();
        let mut search = SearchField::new("Search", &msg::search(), [0.0, 0.0], [240.0, 40.0]);
        search.look = env.look.clone();
        search.hints = InputHints {
            mode: InputMode::Search,
            enter: EnterKey::Search,
            max_chars: Some(80),
        };
        search.text = filters.search.clone();
        let list = List::new(ListConfig::new("List", [0.0; 4]), &Empty);
        let mut s = HistoryScreen {
            env,
            source,
            data: PlayList::default(),
            seen: None,
            read: Read::default(),
            index: None,
            items: Vec::new(),
            filters,
            list,
            search,
            typing: false,
            screen: super::DESIGN,
            zoom: 1.0,
            compact: false,
            list_rect: [0.0; 4],
            strip: [0.0; 3],
            actions_at: [0.0; 3],
            row: None,
            armed: false,
            live: Default::default(),
            today: None,
            since_today: 0.0,
            pressed: false,
            published_scroll: 0.0,
            #[cfg(test)]
            published: Default::default(),
        };
        s.today = s.read_today();
        s.refresh();
        s
    }

    // The data.

    /// Today by the source's clock, in the player's time.
    fn read_today(&self) -> Option<i64> {
        let now = (self.source.now)();
        now.is_finite()
            .then(|| local_day(now, (self.source.tz)(now)))
    }

    /// Reads the clock about once a second: past midnight the headings
    /// say so (whether they changed).
    fn follow_today(&mut self, dt: f32) -> bool {
        self.since_today += dt;
        if self.since_today < 1.0 {
            return false;
        }
        self.since_today = 0.0;
        let today = self.read_today();
        if today == self.today {
            return false;
        }
        self.today = today;
        self.list.refill();
        true
    }

    /// Makes the list again where the plays or the library changed: the
    /// chosen play kept where it still is, else the one in its place.
    /// Whether it did.
    fn refresh(&mut self) -> bool {
        let now = (self.source.plays.generation(), (self.source.library)());
        let read = Read {
            plays: self.source.plays.loaded(),
            failed: self.source.plays.read_failed(),
            songs: (self.source.songs_read)(),
        };
        if self.seen == Some(now) && self.read == read {
            return false;
        }
        self.seen = Some(now);
        self.read = read;
        // Nothing listed until the plays and the songs naming them are
        // in: before then every play would read as a song gone.
        self.data = if read.ready() {
            let settings = Settings::cached();
            let rules = settings.ruleset().key().best_key();
            let index = match &self.index {
                Some((library, songs, named, index))
                    if *library == now.1 && *songs == read.songs && *named == settings =>
                {
                    index.clone()
                }
                _ => {
                    let index = Rc::new(SongIndex::new((self.source.songs)()));
                    self.index = Some((now.1, read.songs, settings.clone(), index.clone()));
                    index
                }
            };
            let tz = self.source.tz.clone();
            PlayList::named(
                &self.source.plays.history(),
                index,
                &rules,
                settings.ddi_percent(),
                &*tz,
            )
        } else {
            PlayList::default()
        };
        self.relist();
        true
    }

    /// The items again for the filters, the chosen play kept.
    fn relist(&mut self) {
        // The play chosen here, else (the screen opened anew on the web,
        // back from a play's results or replay) the one that opened them,
        // once the list is in.
        let back_to = if self.read.ready() {
            take_chosen()
        } else {
            None
        };
        self.relist_to(self.chosen_id().or(back_to));
    }

    /// The items again for the filters: `chosen` chosen where it is
    /// listed, else the play in the place chosen, else the one before.
    fn relist_to(&mut self, chosen: Option<String>) {
        let at = self.list.selected().unwrap_or(0);
        let fold = self.env.fold.clone();
        self.items = self.data.items(&self.filters, &*fold);
        let model = model!(self);
        self.list.reload(&model);
        let to = chosen
            .and_then(|id| {
                let p = self.data.position(&id)?;
                self.items.iter().position(|i| *i == Item::Play(p))
            })
            .or_else(|| self.play_at_or_after(at))
            .or_else(|| self.play_before(at));
        if let Some(to) = to {
            self.list.select(to);
        }
        self.list.finish();
        self.list.refill();
        self.follow();
    }

    fn chosen_id(&self) -> Option<String> {
        self.row.as_ref().map(|r| r.id.clone())
    }

    /// The play shown at item `i`.
    fn play_of(&self, i: usize) -> Option<usize> {
        match self.items.get(i)? {
            Item::Play(p) => Some(*p),
            Item::Day(_) => None,
        }
    }

    fn play_at_or_after(&self, i: usize) -> Option<usize> {
        (i..self.items.len()).find(|&j| self.play_of(j).is_some())
    }

    fn play_before(&self, i: usize) -> Option<usize> {
        (0..i.min(self.items.len()))
            .rev()
            .find(|&j| self.play_of(j).is_some())
    }

    /// The chosen row's facts, from the selection.
    fn follow(&mut self) {
        let found = self.source.found.clone();
        let row = self
            .list
            .selected()
            .and_then(|i| self.play_of(i))
            .and_then(|p| self.data.row(p, &*found));
        if row.as_ref().map(|r| &r.id) != self.row.as_ref().map(|r| &r.id) {
            self.armed = false;
        }
        self.row = row;
    }

    /// The chosen row's actions, by name, with their labels and kinds.
    fn actions(&self) -> Vec<(&'static str, String, &'static str)> {
        let Some(r) = &self.row else {
            return Vec::new();
        };
        let a = r.actions;
        let mut v = Vec::new();
        for name in ACTIONS {
            let (on, label, kind) = match name {
                "Results" => (a.results || self.summary_opens(r), msg::results(), "Button"),
                "Watch" => (a.watch, msg::watch(), "PlayButton"),
                "GoTo" => (a.go_to_song, msg::go_to_song(), "Button"),
                "Play" => (a.play, msg::play(), "PlayButton"),
                _ if self.armed => (a.remove, msg::remove_confirm(), "DangerButton"),
                _ => (a.remove, msg::remove(), "Button"),
            };
            if on {
                v.push((name, label.into(), kind));
            }
        }
        v
    }

    /// Whether the chosen play `r`'s results open from its summary alone
    /// (round DW: its song gone or its chart changed since): never where
    /// the songs could not be read, when nothing says the song is gone.
    fn summary_opens(&self, r: &Row) -> bool {
        !r.actions.results && r.actions.summary && self.read.songs != SongsRead::Failed
    }

    /// The play `r`'s results from its summary alone, over the screen:
    /// their Back comes back here, on the same play.
    fn open_summary(&self, r: &Row, cx: &mut Cx) {
        let Some(s) = self.data.position(&r.id).and_then(|p| self.data.summary(p)) else {
            return;
        };
        let title: String = match &r.title {
            Some(t) if !t.is_empty() => t.clone(),
            _ => msg::song_gone().into(),
        };
        let data = super::results_summary::summary_data(
            &s,
            &title,
            r.artist.as_deref().unwrap_or_default(),
            &chart_text(r),
        );
        cx.push(super::results::ResultsScreen::new(
            self.env.clone(),
            data,
            super::results::ResultsActions::default(),
        ));
    }

    /// The sentence: in the list's place when nothing is listed, else
    /// under it for a chosen play that cannot do everything.
    fn sentence(&self) -> Option<String> {
        if !self.read.ready() {
            // Said once a read failed; nothing while one goes on.
            return self.read.failed.then(|| msg::unread().into());
        }
        if self.data.is_empty() {
            return Some(msg::empty().into());
        }
        if self.items.is_empty() {
            return Some(msg::none_match().into());
        }
        let r = self.row.as_ref()?;
        let name = |o: &PlayOrigin| UiText::data((self.source.source_name)(&o.source));
        match &r.origin {
            None if r.song.is_none() && self.read.songs == SongsRead::Failed => {
                Some(msg::songs_unread().into())
            }
            None if r.song.is_none() && self.summary_opens(r) => Some(msg::gone_kept().into()),
            None if r.song.is_none() => Some(msg::gone().into()),
            None if r.changed && self.summary_opens(r) => Some(msg::chart_changed_kept().into()),
            None if r.changed => Some(msg::chart_changed().into()),
            Some((o, Some(Found::SourceOff))) => Some(msg::source_off(name(o)).into()),
            Some((o, Some(Found::NotInstalled))) => Some(msg::not_installed(name(o)).into()),
            Some((_, None)) if self.summary_opens(r) => Some(msg::gone_kept().into()),
            Some((_, None)) => Some(msg::gone().into()),
            _ => None,
        }
    }

    // The layout.

    fn place(&mut self, vp: ddi_actor::screen::VirtualScreen) -> bool {
        let before = (self.screen, self.zoom, self.compact);
        let (screen, zoom, compact) = super::compact_fit(&self.env, vp);
        self.screen = screen;
        self.zoom = zoom;
        self.compact = compact;
        before != (self.screen, self.zoom, self.compact)
    }

    /// Lays out the strip, the list and the actions; the switches' rows
    /// as they wrap at this width.
    fn lay_out(&mut self) {
        let [w, h] = self.screen;
        let margin = if self.compact { 12.0 } else { 32.0 };
        let cw = if self.compact {
            w - 2.0 * margin
        } else {
            880.0_f32.min(w - 64.0)
        };
        let x = (w - cw) / 2.0;
        let (top, bottom) = if self.compact {
            // The search under the title, full width.
            let fy = 60.0;
            self.search.centre = [w / 2.0, fy + 20.0];
            self.search.size = [cw, 40.0];
            (fy + 52.0, h - 8.0)
        } else {
            let hh = self.env.metric("Header.Height", 64.0);
            let title_end = self.env.metric("Header.TitleEnd", 460.0);
            let fw = 420.0_f32.min(w - margin - title_end).max(200.0);
            self.search.centre = [w - margin - fw / 2.0, hh / 2.0];
            self.search.size = [fw, 42.0];
            (hh + 12.0, h - self.env.metric("Footer.Height", 40.0) - 8.0)
        };
        let switches = self.switch_rows(cw);
        self.strip = [x, top, cw];
        let list_top = top + switches as f32 * 40.0 + 6.0;
        let action_rows = self.action_rows(cw).max(1);
        let actions_h = action_rows as f32 * 48.0;
        self.actions_at = [x, bottom - actions_h, cw];
        self.list_rect = [
            x,
            list_top,
            cw,
            (bottom - actions_h - 8.0 - list_top).max(ROW),
        ];
    }

    /// Lays `widths` out in rows `room` wide: each one's row and x.
    fn flow(widths: &[f32], room: f32, gap: f32) -> Vec<(usize, f32)> {
        let (mut row, mut x) = (0, 0.0);
        widths
            .iter()
            .map(|&w| {
                if x > 0.0 && x + w > room {
                    row += 1;
                    x = 0.0;
                }
                let at = (row, x);
                x += w + gap;
                at
            })
            .collect()
    }

    fn switch_labels() -> [String; 3] {
        SWITCHES.map(|s| (s.label)().into())
    }

    fn pill_width(label: &str) -> f32 {
        look::mono_width(label, 13.0) + 20.0
    }

    fn button_width(label: &str) -> f32 {
        (look::mono_width(label, 15.0) + 32.0).max(96.0)
    }

    fn switch_rows(&self, room: f32) -> usize {
        let widths: Vec<f32> = Self::switch_labels()
            .iter()
            .map(|l| Self::pill_width(l))
            .collect();
        Self::flow(&widths, room, 8.0)
            .last()
            .map_or(1, |(r, _)| r + 1)
    }

    fn action_rows(&self, room: f32) -> usize {
        let widths: Vec<f32> = self
            .actions()
            .iter()
            .map(|(_, l, _)| Self::button_width(l))
            .collect();
        Self::flow(&widths, room, 10.0)
            .last()
            .map_or(0, |(r, _)| r + 1)
    }

    // The tree.

    fn tree(&mut self, cx: &mut Cx) -> Actor {
        let env = self.env.clone();
        self.lay_out();
        let [w, h] = self.screen;
        let mut children = vec![ground(&env, self.screen)];
        // The list.
        let [lx, ly, lw, lh] = self.list_rect;
        let mut config = ListConfig::new("List", [lx, ly, lw, lh]);
        config.component = "History".into();
        config.row = ROW;
        config.header = DAY;
        config.bar = 3.0;
        config.margin = ROW * 2.0;
        config.style = ListStyle::Plain;
        config.glide = !env.reduced();
        self.list.config = config;
        self.list.reset_actors();
        let model = model!(self);
        self.list.reload(&model);
        // The choice brought into view at the list's real size (it was
        // chosen before the list had one: the first heading shows).
        if let Some(i) = self.list.selected() {
            self.list.select(i);
            self.list.finish();
        }
        children.push(self.list.build(&*env.look));
        children.push(self.empty_actor());
        children.push(self.strip_actor());
        children.push(self.actions_actor());
        // The search.
        self.search.hint = msg::search().into();
        children.push(self.search.build(&*env.look));
        if self.compact {
            children.push(super::back_button(&env, [40.0, 40.0], [32.0, 28.0]));
            children.push(left(
                env.text("Title", &msg::title(), 16.0, 700, "Text"),
                64.0,
                28.0,
            ));
        } else {
            children.push(header(&env, cx, w, &msg::title()));
            children.push(self.footer(cx));
        }
        let mut root = Actor::new(Kind::Frame(children));
        super::transitions(
            &mut root,
            &env,
            &[
                ("Header", Edge::HeaderBar),
                ("Back", Edge::HeaderBar),
                ("Title", Edge::HeaderBar),
                ("Search", Edge::HeaderBar),
                ("Footer", Edge::FooterBar),
                ("Switches", Edge::Top),
                ("List", Edge::Right),
                ("Empty", Edge::None),
                ("Actions", Edge::Bottom),
            ],
        );
        if self.zoom != 1.0 {
            call(&mut root, "zoom", &[self.zoom]);
        }
        let _ = h;
        root
    }

    fn footer(&self, cx: &mut Cx) -> Actor {
        let (to_move, choose, search, back, day, more) = (
            msg::hint_move(),
            msg::hint_choose(),
            msg::hint_search(),
            common::back(),
            msg::hint_day(),
            common::more(),
        );
        let note: String = if self.read.ready() && !self.data.is_empty() {
            msg::day_plays(self.listed()).into()
        } else {
            String::new()
        };
        let hints = [
            FooterHint {
                keys: &["↑", "↓"],
                label: &to_move,
                prefix: "",
                drop: 0,
            },
            FooterHint {
                keys: &["ENTER"],
                label: &choose,
                prefix: "",
                drop: 2,
            },
            FooterHint {
                keys: &["/"],
                label: &search,
                prefix: "",
                drop: 1,
            },
            FooterHint {
                keys: &["ESC"],
                label: &back,
                prefix: "",
                drop: 0,
            },
        ];
        super::footer_hints(
            &self.env,
            self.screen,
            &hints,
            &[
                (&[HintAction::Up, HintAction::Down], &to_move),
                (&[HintAction::Confirm, HintAction::Start], &choose),
                (&[HintAction::Previous, HintAction::Next], &day),
                (&[HintAction::More], &more),
                (&[HintAction::Back], &back),
            ],
            &note,
            &[("Link.Back", &back)],
            cx,
        )
    }

    /// How many plays are listed.
    fn listed(&self) -> usize {
        self.items
            .iter()
            .filter(|i| matches!(i, Item::Play(_)))
            .count()
    }

    fn strip_actor(&self) -> Actor {
        let env = &self.env;
        let [x, y, room] = self.strip;
        let labels = Self::switch_labels();
        let widths: Vec<f32> = labels.iter().map(|l| Self::pill_width(l)).collect();
        let on = self.switches();
        let mut c = Vec::new();
        for (i, ((row, px), label)) in Self::flow(&widths, room, 8.0)
            .into_iter()
            .zip(&labels)
            .enumerate()
        {
            let mut pill = look::component_or(
                &*env.look,
                "Pill",
                "Button",
                &Spec::new([widths[i], 32.0], label.as_str()),
            );
            pill.name = SWITCHES[i].name.into();
            let size = super::extent(&mut pill, [widths[i], 32.0]);
            call(
                &mut pill,
                "xy",
                &[x + px + size[0] / 2.0, y + 16.0 + row as f32 * 40.0],
            );
            crate::widgets::play(&mut pill, if on[i] { "Selected" } else { "Available" });
            c.push(pill);
        }
        frame("Switches", c)
    }

    fn switches(&self) -> [bool; 3] {
        SWITCHES.map(|s| (s.on)(&self.filters))
    }

    fn actions_actor(&self) -> Actor {
        let env = &self.env;
        let [x, y, room] = self.actions_at;
        let actions = self.actions();
        let widths: Vec<f32> = actions
            .iter()
            .map(|(_, l, _)| Self::button_width(l))
            .collect();
        let mut c = Vec::new();
        let mut end = x;
        for ((row, bx), ((name, label, kind), w)) in Self::flow(&widths, room, 10.0)
            .into_iter()
            .zip(actions.iter().zip(&widths))
        {
            c.push(env.component(
                kind,
                "Button",
                &Spec::new([*w, 40.0], label.as_str()),
                name,
                [x + bx + w / 2.0, y + 24.0 + row as f32 * 48.0],
            ));
            if row == 0 {
                end = end.max(x + bx + w + 16.0);
            }
        }
        // Why a play has fewer actions, beside them (under the list where
        // they leave no room).
        if !self.items.is_empty()
            && let Some(s) = self.sentence()
        {
            let room_left = x + room - end;
            let (tx, width) = if room_left >= 240.0 {
                (end, room_left)
            } else {
                (x, room)
            };
            let lines = super::dialog::wrap_lines(&s, width, 13.0);
            let ty = y + 24.0 - (lines.len().min(2) as f32 - 1.0) * 8.0;
            for (k, l) in lines.iter().take(2).enumerate() {
                let mut t = env.text(&format!("Note{k}"), &UiText::data(l), 13.0, 400, "Muted");
                look::ellipsized(&mut t, width);
                c.push(left(t, tx, ty + k as f32 * 16.0));
            }
        }
        frame("Actions", c)
    }

    /// The sentence in the list's place when nothing is listed.
    fn empty_actor(&self) -> Actor {
        let env = &self.env;
        let mut c = Vec::new();
        if self.items.is_empty()
            && let Some(s) = self.sentence()
        {
            let [x, y, w, h] = self.list_rect;
            let width = (w - 48.0).min(560.0);
            let lines = super::dialog::wrap_lines(&s, width, 15.0);
            let top = y + h / 3.0 - lines.len() as f32 * 11.0;
            for (k, l) in lines.iter().enumerate() {
                let t = env.text(
                    &format!("Empty{k}"),
                    &UiText::data(l),
                    15.0,
                    400,
                    "Secondary",
                );
                let mut t = t;
                call(&mut t, "xy", &[x + w / 2.0, top + k as f32 * 22.0]);
                c.push(t);
            }
        }
        frame("Empty", c)
    }

    /// Replaces the root's child named `name` with `fresh` (its
    /// transitions set again, at rest), the focus's look kept.
    fn swap(&self, root: &mut Actor, name: &str, edge: Edge, fresh: Actor, cx: &Cx) {
        if let Kind::Frame(children) = &mut root.kind
            && let Some(a) = children.iter_mut().find(|a| a.name == name)
        {
            *a = fresh;
        }
        super::transitions(root, &self.env, &[(name, edge)]);
        if let Some(a) = hit::find_mut(root, name) {
            super::finish_all(a);
        }
        super::restore_focus(root, cx.focused());
    }

    /// The parts that follow the chosen play (its actions, the empty
    /// sentence, the footer's count) built again.
    fn refresh_parts(&mut self, root: &mut Actor, cx: &mut Cx) {
        let before = self.actions_at;
        self.lay_out();
        if before != self.actions_at {
            // The actions take another row: the list's room changes.
            let left = root.tween_time_left();
            *root = self.tree(cx);
            super::relaid(root, left, cx);
        } else {
            let actions = self.actions_actor();
            self.swap(root, "Actions", Edge::Bottom, actions, cx);
            let empty = self.empty_actor();
            self.swap(root, "Empty", Edge::None, empty, cx);
            let strip = self.strip_actor();
            self.swap(root, "Switches", Edge::Top, strip, cx);
            if !self.compact {
                let f = self.footer(cx);
                self.swap(root, "Footer", Edge::FooterBar, f, cx);
            }
        }
        // A focus on a button that went goes to the list.
        if let Some(f) = cx.focused()
            && !self.focusables().iter().any(|n| n.name == f)
        {
            cx.focus(if self.items.is_empty() {
                "Search"
            } else {
                "List"
            });
        }
        self.publish();
    }

    // Moving.

    /// Chooses item `i` (a play), the parts following.
    fn choose(&mut self, i: usize, root: &mut Actor, cx: &mut Cx) {
        if self.items.is_empty() {
            return;
        }
        let i = i.min(self.items.len() - 1);
        let i = self
            .play_at_or_after(i)
            .or_else(|| self.play_before(i))
            .unwrap_or(i);
        self.list.select(i);
        if self.env.reduced() {
            self.list.finish();
        }
        self.follow();
        self.refresh_parts(root, cx);
    }

    /// A step of `by` plays.
    fn step(&mut self, by: i32, root: &mut Actor, cx: &mut Cx) -> bool {
        let Some(at) = self.list.selected() else {
            return false;
        };
        let plays: Vec<usize> = (0..self.items.len())
            .filter(|&j| self.play_of(j).is_some())
            .collect();
        let Some(k) = plays.iter().position(|&j| j >= at) else {
            return false;
        };
        let to = (k as i64 + i64::from(by)).clamp(0, plays.len() as i64 - 1) as usize;
        if plays[to] == at {
            return false;
        }
        self.choose(plays[to], root, cx);
        true
    }

    /// The first play of the next day, or of this day (of the day before
    /// where this is its first).
    fn day_step(&mut self, forward: bool, root: &mut Actor, cx: &mut Cx) {
        let Some(at) = self.list.selected() else {
            return;
        };
        let heading = |j: usize| matches!(self.items.get(j), Some(Item::Day(_)));
        let to = if forward {
            (at + 1..self.items.len()).find(|&j| heading(j))
        } else {
            let own = (0..at).rev().find(|&j| heading(j));
            match own {
                Some(h) if h + 1 < at => Some(h),
                Some(h) => (0..h).rev().find(|&j| heading(j)),
                None => None,
            }
        };
        if let Some(h) = to {
            self.choose(h + 1, root, cx);
        }
    }

    fn rows_a_page(&self) -> i32 {
        ((self.list_rect[3] / ROW).floor() as i32 - 1).max(1)
    }

    // Acting.

    fn call(&self, c: HistoryCall, cx: &mut Cx) -> bool {
        (self.source.shell)(c, cx)
    }

    fn leave(&mut self, cx: &mut Cx) {
        keep_chosen(None);
        if !self.call(HistoryCall::Leave, cx) {
            cx.close(true);
        }
    }

    fn act(&mut self, name: &str, root: &mut Actor, cx: &mut Cx) -> Handled {
        if let Some(s) = SWITCHES.iter().find(|s| s.name == name) {
            (s.flip)(&mut self.filters);
            self.filtered(root, cx);
            return Handled::Yes;
        }
        match name {
            "Back" | "Link.Back" => {
                self.leave(cx);
                return Handled::Yes;
            }
            "List" => {
                if let Some((first, _, _)) = self.actions().first() {
                    cx.focus(*first);
                }
                return Handled::Yes;
            }
            "Search" => {
                self.begin_search(root, cx);
                return Handled::Yes;
            }
            _ => {}
        }
        let Some(r) = self.row.clone() else {
            return Handled::No;
        };
        // Any other action leaves an armed Remove (round R4: one armed
        // before a play's results stayed armed under them on desktop).
        if name != "Remove" && self.armed {
            self.armed = false;
            self.refresh_parts(root, cx);
        }
        match name {
            "Results" if r.actions.results => {
                keep_chosen(Some(r.id.clone()));
                self.call(HistoryCall::Results(r.id), cx);
            }
            "Results" if self.summary_opens(&r) => self.open_summary(&r, cx),
            "Watch" if r.actions.watch => {
                keep_chosen(Some(r.id.clone()));
                self.call(HistoryCall::Watch(r.id), cx);
            }
            "GoTo" if r.actions.go_to_song => {
                if let (Some((song, chart)), Some(style)) = (r.song.clone(), r.style.clone()) {
                    self.call(
                        HistoryCall::GoToSong {
                            song,
                            chart,
                            pack: r.pack.clone(),
                            style,
                        },
                        cx,
                    );
                }
            }
            "Play" if r.actions.play => {
                if let Some((origin, _)) = r.origin.clone() {
                    self.call(HistoryCall::Play { id: r.id, origin }, cx);
                }
            }
            "Remove" if r.actions.remove => {
                if self.armed {
                    self.armed = false;
                    self.call(HistoryCall::Remove(r.id.clone()), cx);
                    self.data.remove(&r.id);
                    self.row = None;
                    // The play that took its place, else the one before.
                    self.relist_to(None);
                    self.refresh_parts(root, cx);
                    cx.focus(if self.row.is_some() { "Remove" } else { "List" });
                } else {
                    self.armed = true;
                    self.refresh_parts(root, cx);
                    cx.focus("Remove");
                }
            }
            _ => return Handled::No,
        }
        Handled::Yes
    }

    /// The filters changed: kept for the session, the list made again.
    fn filtered(&mut self, root: &mut Actor, cx: &mut Cx) {
        keep_filters(self.filters.clone());
        self.relist();
        self.refresh_parts(root, cx);
    }

    fn begin_search(&mut self, root: &mut Actor, cx: &mut Cx) {
        cx.focus(self.search.name.clone());
        let activate = Input::Activate {
            name: self.search.name.clone(),
        };
        self.search.input(&activate, root, cx, &|_| Vec::new());
        self.typing = true;
    }

    fn stop_typing(&mut self, root: &mut Actor, cx: &mut Cx) {
        if self.typing {
            self.search.stop(root, cx);
        }
        self.typing = false;
        if cx.focused() == Some(self.search.name.as_str()) && !self.items.is_empty() {
            cx.focus("List");
        }
    }

    fn more(&self, cx: &mut Cx) {
        let mut items: Vec<(String, String)> = self
            .actions()
            .into_iter()
            .map(|(n, l, _)| (n.to_string(), l))
            .collect();
        items.push(("Search".into(), msg::hint_search().into()));
        for (s, l) in SWITCHES.iter().zip(Self::switch_labels()) {
            items.push((s.name.to_string(), l));
        }
        super::action_menu(&self.env, &msg::more_title(), items, MORE, cx);
    }

    /// The view's scroll alone published again.
    fn publish_scroll(&self) {
        let scroll = self.list.scroll();
        let mut st = self.env.state.borrow_mut();
        match st.history.as_mut() {
            Some(v) => v.scroll = scroll,
            None => {
                drop(st);
                self.publish();
            }
        }
    }

    fn publish(&self) {
        #[cfg(test)]
        self.published.set(self.published.get() + 1);
        let found = self.source.found.clone();
        let mut lines = Vec::new();
        for (i, item) in self.items.iter().enumerate().take(VIEW_LINES) {
            match item {
                Item::Day(d) => lines.push(format!(
                    "# {} · {} · {}",
                    day_text(*d),
                    day_words(*d, self.today),
                    day_count(&self.items, i)
                )),
                Item::Play(p) => {
                    if let Some(r) = self.data.row(*p, &*found) {
                        lines.push(format!(
                            "{}|{}|{}|{}|{}|{}",
                            r.id,
                            r.time,
                            r.title.clone().unwrap_or_default(),
                            chart_text(&r),
                            format!("{} {} {}", r.grade, r.score, r.lamp_text).trim(),
                            marks(&r, &*self.source.source_name).join(", "),
                        ));
                    }
                }
            }
        }
        let view = HistoryView {
            lines,
            listed: self.listed(),
            kept: self.data.len(),
            selected: self.chosen_id(),
            actions: self
                .actions()
                .into_iter()
                .map(|(n, _, _)| n.to_string())
                .collect(),
            armed: self.armed,
            search: self.filters.search.clone(),
            switches: self.switches(),
            sentence: self.sentence(),
            scroll: self.list.scroll(),
        };
        let mut st = self.env.state.borrow_mut();
        st.screen = "history".into();
        st.compact = self.compact;
        st.reduced_motion = self.env.reduced();
        st.history = Some(view);
    }
}

struct Model<'a> {
    items: &'a [Item],
    data: &'a PlayList,
    found: &'a dyn Fn(&PlayOrigin) -> Option<Found>,
    source_name: &'a dyn Fn(&str) -> String,
    today: Option<i64>,
    /// The library's songs could not be read: a play they would name
    /// says so, never that its song is gone.
    songs_failed: bool,
}

/// A day's heading: "Today", "Yesterday", else its date in the
/// language's form.
fn day_words(day: i64, today: Option<i64>) -> String {
    match day_name(day, today) {
        DayName::Today => msg::day_today().into(),
        DayName::Yesterday => msg::day_yesterday().into(),
        DayName::Date { year, month, day } => msg::day_date(year.to_string(), month, day).into(),
    }
}

impl ListModel for Model<'_> {
    fn len(&self) -> usize {
        self.items.len()
    }

    fn kind(&self, i: usize) -> ItemKind {
        match self.items[i] {
            Item::Day(_) => ItemKind::Header,
            Item::Play(_) => ItemKind::Row,
        }
    }

    fn key(&self, i: usize) -> Option<u64> {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        match self.items[i] {
            Item::Day(d) => (0u8, d).hash(&mut h),
            Item::Play(p) => (1u8, self.data.id(p)?).hash(&mut h),
        }
        Some(h.finish())
    }

    fn fill(&self, i: usize, item: &mut Actor, cx: &mut Cx) {
        match self.items[i] {
            Item::Day(d) => {
                set_text(item, "Title", &day_words(d, self.today));
                set_text(item, "Count", &msg::day_plays(day_count(self.items, i)));
            }
            Item::Play(p) => {
                let Some(r) = self.data.row(p, self.found) else {
                    return;
                };
                let title: String = match &r.title {
                    Some(t) if !t.is_empty() => UiText::data(t).into(),
                    _ if self.songs_failed => msg::song_unread().into(),
                    _ => msg::song_gone().into(),
                };
                set_text(item, "Title", &title);
                let mut line = vec![UiText::data(&r.time).to_string()];
                let chart = chart_text(&r);
                if !chart.is_empty() {
                    line.push(chart);
                }
                line.extend(marks(&r, self.source_name));
                set_text(item, "Subtitle", &line.join(" · "));
                let banner = r.banner.as_deref().map(|b| cx.texture(b, 96.0));
                set_image(item, "Banner", banner);
                crate::widgets::play(
                    item,
                    if r.song.is_some() {
                        "Available"
                    } else {
                        "Unavailable"
                    },
                );
                set_text(item, "Grade", &UiText::data(&r.grade));
                let score = if r.pending {
                    format!("{} …", r.score)
                } else {
                    r.score.clone()
                };
                set_text(item, "Score", &UiText::data(&score));
                set_text(item, "Lamp", &UiText::data(r.lamp_text));
                if let Some(l) = part(item, "Lamp") {
                    crate::widgets::play(l, &format!("Lamp.{}", r.lamp));
                }
            }
        }
    }
}

/// What the list was made from: whether the plays are in, or their
/// read failed, and whether the songs naming them are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Read {
    plays: bool,
    failed: bool,
    songs: SongsRead,
}

impl Default for Read {
    fn default() -> Read {
        Read {
            plays: false,
            failed: false,
            songs: SongsRead::Reading,
        }
    }
}

impl Read {
    /// The plays and the songs are in (the songs' read may have failed:
    /// the plays are listed, those it would name saying so).
    fn ready(self) -> bool {
        self.plays && self.songs != SongsRead::Reading
    }

    /// Something is still being read, and nothing failed meanwhile.
    fn waits(self) -> bool {
        !self.ready() && !self.failed
    }
}

/// No items (before the first layout).
struct Empty;

impl ListModel for Empty {
    fn len(&self) -> usize {
        0
    }
    fn kind(&self, _: usize) -> ItemKind {
        ItemKind::Row
    }
    fn fill(&self, _: usize, _: &mut Actor, _: &mut Cx) {}
}

/// A row's chart as song select names it ("Single · HARD 9"), a
/// generated version marked; a found song's as its source said.
fn chart_text(r: &Row) -> String {
    let Some(c) = &r.chart else {
        return String::new();
    };
    let style = super::data::style_name(&c.style, &c.style);
    let chart: String = match &c.entry {
        Some(e) => super::select::chart_shown(e).into(),
        None => UiText::data(format!(
            "{} {}",
            c.difficulty.name().to_uppercase(),
            c.meter
        ))
        .into(),
    };
    format!("{style} · {chart}")
}

/// A row's marks, in words: its rules where not the current ones, judged
/// again, autoplay, best, the source that found it.
fn marks(r: &Row, source_name: &dyn Fn(&str) -> String) -> Vec<String> {
    let mut v = Vec::new();
    if let Some(rules) = &r.ruleset {
        v.push(UiText::data(rules).into());
    }
    if r.rejudged {
        v.push(msg::rejudged().into());
    }
    if r.autoplay {
        v.push(msg::autoplay().into());
    }
    if r.best {
        v.push(msg::best().into());
    }
    if let Some((o, _)) = &r.origin {
        v.push(msg::found_by(UiText::data(source_name(&o.source))).into());
    }
    v
}

impl Screen for HistoryScreen {
    fn name(&self) -> &str {
        "history"
    }

    fn shared_bars(&self) -> bool {
        true
    }

    fn presentation(&self) -> Option<crate::look::Presentation<'_>> {
        Some(self.env.presentation())
    }

    fn active_element(&self, focused: Option<&str>) -> Option<String> {
        match focused {
            Some("List") => self.list.selected().and_then(|i| self.list.item_actor(i)),
            Some("Back") if !self.compact => Some("Link.Back".into()),
            other => other.map(str::to_owned),
        }
    }

    fn cursor(&self, target: &hit::Target) -> Option<crate::request::Cursor> {
        self.search.cursor(target)
    }

    fn animating(&self) -> bool {
        // Frames on while the plays and the songs are read (never once a
        // read failed: the shells wake the screen when they are read
        // again), so the list comes in once they are, and while the list moves by itself (a flick, a
        // glide): a tap after it then chooses (round BT2).
        self.live.animating(&self.env) || self.read.waits() || self.list.animating()
    }

    fn closing(&mut self, _cx: &mut Cx) {
        self.env.state.borrow_mut().history = None;
    }

    fn shown(&mut self, shown: bool, root: &mut Actor, cx: &mut Cx) {
        // Covered (a play's results over it on desktop): an armed Remove
        // is not left armed under it.
        if !shown && self.armed {
            self.armed = false;
            self.refresh_parts(root, cx);
            self.publish();
        }
    }

    fn focusables(&self) -> Vec<Focusable> {
        // The list first: what the screen opens on.
        let mut v = Vec::new();
        if !self.items.is_empty() {
            v.push(Focusable::new_list("List"));
        }
        v.push(Focusable::new("Search"));
        v.extend(SWITCHES.iter().map(|s| Focusable::new(s.name)));
        v.extend(
            self.actions()
                .into_iter()
                .map(|(n, _, _)| Focusable::new(n)),
        );
        v.push(Focusable::new("Back"));
        if !self.compact {
            v.push(Focusable::new("Link.Back"));
        }
        v
    }

    fn build(&mut self, cx: &mut Cx) -> Actor {
        self.place(cx.viewport().screen);
        self.refresh();
        let root = self.tree(cx);
        self.publish();
        root
    }

    fn update(&mut self, dt: f32, root: &mut Actor, cx: &mut Cx) {
        let relaid = self.place(cx.viewport().screen);
        let was_empty = self.items.is_empty();
        if self.refresh() || relaid {
            let left = root.tween_time_left();
            *root = self.tree(cx);
            super::relaid(root, left, cx);
            self.publish();
            super::restore_focus(root, cx.focused());
            if was_empty && !self.items.is_empty() && !self.pressed {
                cx.focus("List");
            }
        }
        if cx.is_current_screen() {
            self.live.tick(root, "Wordmark", &self.env, cx);
        }
        let event = {
            let look = self.env.look.clone();
            let model = model!(self);
            self.list.update(dt, root, &model, &*look, cx)
        };
        match event {
            Some(ListEvent::Selected(i)) => self.choose(i, root, cx),
            Some(ListEvent::Activated(_)) => {
                self.act("List", root, cx);
            }
            None => {}
        }
        let new_day = self.follow_today(dt);
        let scroll = self.list.scroll();
        let scrolled = scroll != self.published_scroll;
        self.published_scroll = scroll;
        if cx.is_current_screen() {
            if new_day || self.env.state.borrow().screen != "history" {
                self.publish();
            } else if scrolled {
                // The scroll alone changed: the rows are not built again
                // for it (round R4: a glide built 200 a frame).
                self.publish_scroll();
            }
        }
    }

    fn message(&mut self, m: &Message, root: &mut Actor, cx: &mut Cx) {
        if m.name == crate::controller_hints::CHANGED {
            let left = root.tween_time_left();
            *root = self.tree(cx);
            super::relaid(root, left, cx);
        }
        if let Some(e) = self.search.message(m, root, cx) {
            self.field_event(e, root, cx);
        }
        // The More menu's choice acts as its button would.
        if let Some(action) = super::menu_pick(m, MORE).map(str::to_string) {
            self.act(&action, root, cx);
        }
    }

    fn input(&mut self, input: &Input, root: &mut Actor, cx: &mut Cx) -> Handled {
        if !matches!(
            input,
            Input::Focus { .. } | Input::Hover { .. } | Input::CancelDirections
        ) {
            self.pressed = true;
        }
        // The search field first.
        let popup_before = self.search.popup_open();
        let (h, e) = self.search.input(input, root, cx, &|_| Vec::new());
        match input {
            Input::Activate { name } if *name == self.search.name => self.typing = true,
            Input::Text { change, .. } => match change {
                TextChange::Blurred => self.stop_typing(root, cx),
                TextChange::Cancel if !popup_before => self.stop_typing(root, cx),
                _ => {}
            },
            _ => {}
        }
        if let Some(e) = e {
            self.field_event(e, root, cx);
        }
        if h == Handled::Yes {
            return h;
        }
        let on_list = cx.focused() == Some("List");
        // A move away from an armed Remove disarms it (the move is the
        // menu's, but on the list, where it steps the list).
        if self.armed && matches!(input, Input::Menu { action, .. } if action.is_direction()) {
            self.armed = false;
            self.refresh_parts(root, cx);
            if !on_list {
                return Handled::No;
            }
        }
        match input {
            Input::Activate { name } => {
                let name = name.clone();
                return self.act(&name, root, cx);
            }
            Input::Key(k) if k.down && !k.composing && !self.typing => match k.code.as_str() {
                _ if k.key == "/" => {
                    self.begin_search(root, cx);
                    return Handled::Yes;
                }
                "PageDown" | "PageUp" if !self.items.is_empty() => {
                    let by = self.rows_a_page();
                    self.step(if k.code == "PageDown" { by } else { -by }, root, cx);
                    cx.focus("List");
                    return Handled::Yes;
                }
                "Home" if !self.items.is_empty() => {
                    self.choose(0, root, cx);
                    cx.focus("List");
                    return Handled::Yes;
                }
                "End" if !self.items.is_empty() => {
                    let last = self.items.len() - 1;
                    self.choose(last, root, cx);
                    cx.focus("List");
                    return Handled::Yes;
                }
                _ => {}
            },
            Input::Menu { action, repeat } => match action {
                MenuAction::Back => {
                    self.leave(cx);
                    return Handled::Yes;
                }
                MenuAction::More => {
                    self.more(cx);
                    return Handled::Yes;
                }
                MenuAction::Previous | MenuAction::Next if !self.items.is_empty() => {
                    self.day_step(*action == MenuAction::Next, root, cx);
                    cx.focus("List");
                    return Handled::Yes;
                }
                MenuAction::Up | MenuAction::Down if on_list => {
                    let by = if *action == MenuAction::Up { -1 } else { 1 };
                    if self.step(by, root, cx) {
                        return Handled::Yes;
                    }
                    // At an end: a fresh press goes on (the switches above,
                    // the actions below); a held one stays.
                    return if *repeat { Handled::Yes } else { Handled::No };
                }
                MenuAction::Start if on_list => {
                    return self.act("List", root, cx);
                }
                _ => {}
            },
            _ => {}
        }
        // Taps, the wheel and drags on the list.
        if !matches!(input, Input::Menu { .. }) {
            let (h, e) = {
                let model = model!(self);
                self.list.input(input, root, &model)
            };
            match e {
                Some(ListEvent::Selected(i)) => self.choose(i, root, cx),
                Some(ListEvent::Activated(_)) => {
                    self.act("List", root, cx);
                }
                None => {}
            }
            if h == Handled::Yes {
                return h;
            }
        }
        Handled::No
    }
}

impl HistoryScreen {
    fn field_event(&mut self, e: FieldEvent, root: &mut Actor, cx: &mut Cx) {
        match e {
            FieldEvent::Changed(t) => {
                self.filters.search = t;
                self.filtered(root, cx);
            }
            FieldEvent::Submitted(t) => {
                if t != self.filters.search {
                    self.filters.search = t;
                    self.filtered(root, cx);
                }
                // The field's own typing ended too, so that an empty one
                // shows its placeholder again (round BT2).
                self.typing = false;
                self.search.stop(root, cx);
                if !self.items.is_empty() {
                    cx.focus("List");
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "history_tests.rs"]
pub(crate) mod tests;
