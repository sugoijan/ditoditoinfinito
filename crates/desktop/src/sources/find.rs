//! Find songs on desktop (plan `source-plugins`, stage 2): the
//! page's model ([`ddi_ui::screens::find_songs`]) over the sources the
//! game holds ([`super::Sources`]). It asks the chosen source (a search
//! once the field rests, a page more, a fetch), takes the host's answers
//! each frame the page shows, and hands a fetched item on: its songs
//! listed alone by song select's machinery and played without importing
//! (`crate::songs::found_screen`), or written into the library
//! ([`super::import`], on a thread) and the library read again.
//!
//! A source that fails says so on the page, in the game's words (its own
//! as Details), and the game goes on.
//!
//! Opened from an online room (stage 3, [`room_screen`]): a result is
//! added to the room's list (Add to room: a plugin's fetched first, the
//! library's copy given where the content fetched is the library's; This
//! computer's the library's copy at once where the library has it)
//! through the room's client as My songs adds a song,
//! with the same checks and the same words, its item kept for the room
//! (`super::rooms`).
//!
//! Every play of a song found is kept (`super::fetched::keeps_as`): the
//! page lists the songs played before from the source chosen from their
//! plays' origins ([`ddi_ui::state::history::History::played_before`],
//! at most [`PLAYED_MAX`] a source, no source asked to list them), and
//! those of sources not on now with why; Play on one asks its source what
//! the item is now (`Describe`) and fetches its current revision (saying
//! so where that is not the one last played), then lists its songs as Play
//! on a result does. A source without metadata is fetched by the revision
//! last played; one that says it no longer has the item marks its row so
//! for the run. Nothing is deleted.
//!
//! Import from This computer adds the song's folder to the library's song
//! folders in place (`super::this_computer::InPlace`), copying nothing
//! and recording nothing in the import catalog; a plugin's songs are
//! written into the import store as before.
//!
//! How far a result may go is its source's level lowered by its item's
//! (`super::Reach`): below `rooms` it offers no Add to room, below `keep`
//! no Import, and its line says why; each is checked again at the press
//! and once the item is fetched (by the level the store keeps), and the
//! import checks it itself (`super::import::import`).

use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;

use ddi_source_host::host::{Event, Failure, HostFailure, Request, Stop};
use ddi_source_host::protocol::{FailCode, Input, InputKind, ItemMeta, OpId, Step as HostStep};
use ddi_source_host::store::{FetchedSong, ItemKey};
use ddi_ui::Cx;
use ddi_ui::screens::Env;
use ddi_ui::screens::data::SongEntry;
use ddi_ui::screens::find_songs::{
    Busy, FindModel, FindPress, FindView, Note, PlayedSection, PlayedState, PlayedView, Problem,
    ResultView, RoomOffer, SourceName, SourceView, Step,
};
use ddi_ui::screens::room_dialogs::NoticeDialog;
use ddi_ui::state::history::{PlayOrigin, PlayedBefore, Plays};
use ddi_ui::state::room::{Refusal, SharedRoom, Unsupported};

use super::Reach;
use super::this_computer;
use crate::preview::SharedPlayer;
use crate::songs::Songs;

/// How long the search field rests before it is searched.
const REST_S: f64 = 0.35;

/// Results asked for a page.
const PAGE: u32 = 50;

/// The songs played before a source lists, the most recent first (the
/// rest counted; their plays kept all the same).
pub const PLAYED_MAX: usize = 50;

/// How often a source's songs played before were worked out from the
/// history (each goes through every play kept), in this process: for
/// tests that they are worked out when the history or the source
/// changes, not each time the page is drawn again.
static PLAYED_READS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// [`PLAYED_READS`].
pub fn played_reads() -> usize {
    PLAYED_READS.load(std::sync::atomic::Ordering::Relaxed)
}

/// How often the sources with songs played before were worked out from
/// the history (each goes through every play kept), in this process: for
/// tests, as [`PLAYED_READS`].
static SOURCE_READS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// [`SOURCE_READS`].
pub fn source_reads() -> usize {
    SOURCE_READS.load(std::sync::atomic::Ordering::Relaxed)
}

/// The sources the history has songs played before from, counted.
fn read_sources(plays: &Plays) -> Vec<String> {
    SOURCE_READS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    plays.history().origin_sources()
}

/// A source's songs played before ([`PLAYED_MAX`] of them) and how many
/// in all.
type Played = (Vec<PlayedBefore>, usize);

/// The history's songs played before from `source`, counted.
fn read_played(plays: &Plays, source: &str) -> Played {
    PLAYED_READS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    plays.history().played_before(source, PLAYED_MAX)
}

/// What the history's songs played before came to at its generation
/// `generation` (worked out as they are asked).
#[derive(Default)]
struct PlayedKept {
    generation: u64,
    by_source: BTreeMap<String, Played>,
    sources: Option<Vec<String>>,
}

impl PlayedKept {
    /// What is kept, for the history's `generation`: emptied where it
    /// was another's.
    fn at(&mut self, generation: u64) -> &mut PlayedKept {
        if self.generation != generation {
            *self = PlayedKept {
                generation,
                ..PlayedKept::default()
            };
        }
        self
    }
}

/// What a fetch is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Purpose {
    Play,
    Import,
    /// Added to the online room the page was opened from.
    Room,
}

struct Fetching {
    op: OpId,
    source: String,
    item: ItemMeta,
    purpose: Purpose,
    step: Option<Step>,
    done: Option<u64>,
    total: Option<u64>,
    /// A song played before fetched again: its origin, and whether its
    /// source has another revision of it now.
    again: Option<(PlayOrigin, bool)>,
}

impl Fetching {
    /// Fetch `op` of `source`'s `item` for `purpose`, nothing heard of it
    /// yet.
    fn new(
        op: OpId,
        source: String,
        item: ItemMeta,
        purpose: Purpose,
        again: Option<(PlayOrigin, bool)>,
    ) -> Fetching {
        Fetching {
            op,
            source,
            item,
            purpose,
            step: None,
            done: None,
            total: None,
            again,
        }
    }
}

/// A song played before, its source asked what the item is now: to play
/// it, or to add it to the room the page was opened from.
struct Describing {
    op: OpId,
    source: String,
    origin: PlayOrigin,
    purpose: Purpose,
}

/// A work's address opened by the chosen source (`input.url`), its scope
/// then fetched and imported.
struct Opening {
    op: OpId,
    source: String,
    address: String,
}

/// An import this page started: it runs and ends with the sources
/// (`crate::songs::Songs::poll_source_imports`), the page told how.
struct Importing {
    title: String,
    source: String,
    item: String,
    key: ItemKey,
}

/// The page's model.
pub struct Finder {
    env: Env,
    songs: Rc<Songs>,
    sound: Option<SharedPlayer>,
    version: u64,
    /// The source chosen, by its id (a source switched on or off under
    /// the page moves no other into its place).
    chosen: Option<String>,
    /// The sources offered as last seen, by id: a change looked at each
    /// frame.
    offered_seen: Vec<String>,
    query: String,
    /// When the field changed and was not searched yet.
    typed_at: Option<f64>,
    /// The field changed since its last search (searched at the next
    /// frame's rest).
    dirty: bool,
    searched: bool,
    search: Option<(OpId, String)>,
    results: Vec<ItemMeta>,
    /// The source the results are of.
    results_from: Option<String>,
    cursor: Option<String>,
    total: Option<u64>,
    fetching: Option<Fetching>,
    importing: Option<Importing>,
    problem: Option<Problem>,
    details: Option<String>,
    note: Option<Note>,
    /// Sources off for this run, by id, and why.
    off: BTreeMap<String, Problem>,
    /// The library's songs' keys (`song_key`), for "In your library",
    /// and how many songs it had when they were worked out.
    library_keys: Rc<HashSet<String>>,
    library_seen: usize,
    /// Items imported before, by source and item (the import's catalog).
    imported: HashSet<(String, String)>,
    /// A found item's songs to show over the page (the next frame).
    show: Option<(String, Vec<FetchedSong>)>,
    /// The online room the page was opened from (stage 3), and its
    /// version as last shown.
    room: Option<SharedRoom>,
    room_seen: u64,
    /// A fetched item's songs to add to the room (the next frame).
    add: Option<Vec<FetchedSong>>,
    /// The play history (the songs played before), and its generation as
    /// last shown.
    plays: Option<Rc<Plays>>,
    plays_seen: u64,
    /// The songs played before by source, and the sources with any, as
    /// worked out at the history's generation it says: again only once
    /// the history changes.
    played_kept: RefCell<PlayedKept>,
    /// A song played before being looked up at its source.
    describing: Option<Describing>,
    /// Items their sources said they no longer have, by source and item
    /// (this run).
    gone: HashSet<(String, String)>,
    /// The address field's text (a source that takes a work's address).
    address: String,
    opening: Option<Opening>,
}

/// Why a source is off for the run, in the page's words.
fn off_problem(why: &Stop) -> Problem {
    match why {
        Stop::Incompatible { plugin_newer: true } => Problem::NeedsNewerGame,
        Stop::Incompatible {
            plugin_newer: false,
        } => Problem::TooOld,
        Stop::InvalidHello(_) => Problem::Misbehaved,
        Stop::ProgramChanged => Problem::ProgramChanged,
        _ => Problem::OffForTheRun,
    }
}

impl Drop for Finder {
    fn drop(&mut self) {
        if let Ok(mut sources) = self.songs.sources.try_borrow_mut()
            && let Some(s) = sources.as_mut()
        {
            s.finder(false);
        }
    }
}

impl Finder {
    pub fn new(
        env: Env,
        songs: Rc<Songs>,
        sound: Option<SharedPlayer>,
        room: Option<SharedRoom>,
    ) -> Finder {
        // What was read of the folders before is read again.
        if let Some(t) = songs
            .sources
            .borrow()
            .as_ref()
            .and_then(|s| s.this_computer.clone())
        {
            t.refresh();
        }
        let plays = songs.plays.clone();
        let offered: Vec<String> = songs
            .sources
            .borrow()
            .as_ref()
            .map(|s| s.offered().into_iter().map(|(id, _)| id).collect())
            .unwrap_or_default();
        // The host's events are this page's from now; the sources off for
        // the run already said so in theirs (taken where they happened).
        let off: BTreeMap<String, Problem> = match songs.sources.borrow_mut().as_mut() {
            Some(s) => {
                s.finder(true);
                offered
                    .iter()
                    .filter_map(|id| Some((id.clone(), off_problem(&s.host.off_why(id)?))))
                    .collect()
            }
            None => BTreeMap::new(),
        };
        let mut f = Finder {
            env,
            songs,
            sound,
            version: 0,
            chosen: offered.first().cloned(),
            offered_seen: offered,
            query: String::new(),
            typed_at: None,
            dirty: false,
            searched: false,
            search: None,
            results: Vec::new(),
            results_from: None,
            cursor: None,
            total: None,
            fetching: None,
            importing: None,
            problem: None,
            details: None,
            note: None,
            off,
            library_keys: Rc::default(),
            library_seen: usize::MAX,
            imported: super::import::catalog()
                .into_iter()
                .map(|r| (r.source, r.item))
                .collect(),
            show: None,
            room,
            room_seen: 0,
            add: None,
            plays,
            plays_seen: 0,
            played_kept: RefCell::new(PlayedKept {
                generation: u64::MAX,
                ..PlayedKept::default()
            }),
            describing: None,
            gone: HashSet::new(),
            address: String::new(),
            opening: None,
        };
        f.library_changed();
        // This computer with folders, or a plugin: everything listed at
        // once.
        if f.folders().is_none_or(|f| !f.is_empty()) {
            f.dirty = true;
        }
        f
    }

    fn changed(&mut self) {
        self.version += 1;
    }

    /// Whether source `id` is reached by a work's address alone, and
    /// whether it searches ([`super::Sources::asked_by`]).
    fn asked_by(&self, id: &str) -> (bool, bool) {
        self.songs
            .sources
            .borrow()
            .as_ref()
            .map_or((false, true), |s| s.asked_by(id))
    }

    /// The address typed, opened by the chosen source: its scope then
    /// fetched and imported.
    fn open_address(&mut self) {
        if self.busy() {
            return;
        }
        let Some(source) = self.chosen_id() else {
            return;
        };
        let address = self.address.trim().to_string();
        if !self.asked_by(&source).0 || address.is_empty() {
            return;
        }
        self.clear_said();
        let op = self.request(
            &source,
            Request::Open(Input {
                kind: InputKind::Url,
                value: address.clone(),
            }),
        );
        self.opening = op.map(|op| Opening {
            op,
            source,
            address,
        });
        self.changed();
    }

    /// The scope a work's address opened, fetched as an item for Import
    /// (its source neither searches nor browses: `AppMessage::Open`).
    fn opened(&mut self, o: Opening, scope: String, title: Option<String>) {
        let item = ItemMeta {
            id: scope.clone(),
            title: title.unwrap_or_else(|| o.address.clone()),
            ..ItemMeta::default()
        };
        // The source's own level (no results it is of).
        let reach = self.source_reach(&o.source).narrowed(item.reach);
        if let Some(p) = Self::refused_for(reach, Purpose::Import) {
            self.problem = Some(p);
            return;
        }
        let op = self.request(
            &o.source,
            Request::Fetch {
                item: scope,
                revision: None,
                size: None,
                reach: None,
            },
        );
        if let Some(op) = op {
            self.fetching = Some(Fetching::new(op, o.source, item, Purpose::Import, None));
        }
    }

    /// The sources offered now: `(id, its plugin's name)`.
    fn offered(&self) -> Vec<(String, Option<String>)> {
        self.songs
            .sources
            .borrow()
            .as_ref()
            .map(|s| s.offered())
            .unwrap_or_default()
    }

    /// The source chosen, while it is offered.
    fn chosen_id(&self) -> Option<String> {
        let chosen = self.chosen.as_ref()?;
        self.offered()
            .into_iter()
            .any(|(id, _)| id == *chosen)
            .then(|| chosen.clone())
    }

    /// Source `id`'s name as the page says it.
    fn source_name(&self, id: &str) -> String {
        match self.offered().into_iter().find(|(i, _)| i == id) {
            Some((_, Some(name))) => name,
            _ => ddi_l10n::msg::sources::this_computer().into(),
        }
    }

    /// Result `id` of the results shown, with the source they are of.
    fn result(&self, id: &str) -> Option<(ItemMeta, String)> {
        let item = self.results.iter().find(|r| r.id == id)?.clone();
        Some((item, self.results_from.clone()?))
    }

    /// The sources offered changed under the page (Options → Plugins over
    /// it switched one on or off): where the source chosen is gone, what
    /// was of it goes too (its results, what runs, what it said), and the
    /// first source offered is chosen and searched.
    fn offered_changed(&mut self) {
        let ids: Vec<String> = self.offered().into_iter().map(|(id, _)| id).collect();
        if ids == self.offered_seen {
            return;
        }
        self.offered_seen = ids.clone();
        self.changed();
        if self.chosen.as_ref().is_some_and(|c| ids.contains(c)) {
            return;
        }
        self.cancel_all();
        self.chosen = ids.first().cloned();
        self.results.clear();
        self.results_from = None;
        self.cursor = None;
        self.total = None;
        self.clear_said();
        self.searched = false;
        if self.folders().is_none_or(|f| !f.is_empty()) {
            self.dirty = true;
        }
    }

    /// This computer's folders, while it is the source chosen.
    fn folders(&self) -> Option<Vec<std::path::PathBuf>> {
        if self.chosen_id().as_deref() != Some(this_computer::ID) {
            return None;
        }
        let sources = self.songs.sources.borrow();
        sources
            .as_ref()?
            .this_computer
            .as_ref()
            .map(|t| t.folders())
    }

    /// "In your library" worked out again where the library changed (an
    /// import, a scan).
    fn library_changed(&mut self) {
        let n = self
            .songs
            .library
            .borrow()
            .as_ref()
            .map_or(0, |l| l.songs.len());
        if n != self.library_seen {
            self.library_seen = n;
            self.library_keys = self.songs.library_keys();
            self.changed();
        }
    }

    /// How far result `r`'s songs may go: the level of the source the
    /// results are of, lowered by the item's own (never raised).
    fn reach_of(&self, r: &ItemMeta) -> Reach {
        self.results_from
            .as_ref()
            .and_then(|id| Some(self.songs.sources.borrow().as_ref()?.reach(id)))
            .unwrap_or(Reach::Play)
            .narrowed(r.reach)
    }

    /// Why a result of level `reach` may not be used as `purpose` wants,
    /// in the page's words (the same as its line's), or `None`.
    fn refused_for(reach: Reach, purpose: Purpose) -> Option<Problem> {
        match purpose {
            Purpose::Play => None,
            Purpose::Room if !reach.rooms() => Some(Problem::PlayOnly),
            Purpose::Import if !reach.keeps() => Some(if reach.rooms() {
                Problem::NotForKeeping
            } else {
                Problem::PlayOnly
            }),
            Purpose::Room | Purpose::Import => None,
        }
    }

    /// What result `r` offers the room the page was opened from.
    fn room_offer(&self, r: &ItemMeta) -> RoomOffer {
        let Some(room) = &self.room else {
            return RoomOffer::None;
        };
        if !self.reach_of(r).rooms() {
            return RoomOffer::NotForRooms;
        }
        // By the key its source states, else by its songs as fetched in
        // this run (a source that states none).
        let mut keys: Vec<String> = r.song_key.iter().cloned().collect();
        if keys.is_empty()
            && let Some(source) = self.results_from.clone()
            && let Some(store) = super::fetched::store()
            && let Ok(st) = store.lock()
        {
            let key = ItemKey::of(&source, &r.id, r.revision.as_deref());
            keys.extend(
                st.songs(key)
                    .unwrap_or_default()
                    .iter()
                    .filter_map(|s| s.song_key.clone()),
            );
        }
        let room = room.borrow();
        let listed = keys.into_iter().any(|k| {
            room.state()
                .songs
                .by_key(&ddi_room::SongKey::new(k))
                .is_some()
        });
        if listed {
            RoomOffer::InRoom
        } else {
            RoomOffer::Add
        }
    }

    /// Result `id` added to the room: the room's checks first; the
    /// library's own copy where it has the song, else fetched first.
    fn add_to_room(&mut self, id: &str, cx: &mut Cx) {
        if self.fetching.is_some() || self.importing.is_some() {
            return;
        }
        let (Some(room), Some((item, source))) = (self.room.clone(), self.result(id)) else {
            return;
        };
        // Checked here, not only by the button's absence.
        if let Some(p) = Self::refused_for(self.reach_of(&item), Purpose::Room) {
            self.problem = Some(p);
            self.changed();
            return;
        }
        // The room's own checks before an addition, as My songs makes them.
        let refused = {
            let r = room.borrow();
            r.add_refusal()
                .or_else(|| r.styles_refusal(item.charts.iter().map(|c| c.style.as_str())))
        };
        if let Some(why) = refused {
            NoticeDialog::show_refusal(self.env.clone(), &room, &why, cx);
            return;
        }
        // The library's copy at once by the key This computer states (the
        // game's own, from the files); a plugin's is what it says, so its
        // song is fetched first and the content fetched decides
        // (`add_fetched`).
        let mine = item
            .song_key
            .as_ref()
            .filter(|_| source == this_computer::ID)
            .and_then(|k| self.library_song(k));
        match mine {
            Some(song) => self.add_entries(&room, vec![song], cx),
            None => self.fetch(id, Purpose::Room),
        }
    }

    /// The library's song of song key `key` (its charts' content), as the
    /// room's list is given it.
    fn library_song(&self, key: &str) -> Option<SongEntry> {
        if !self.library_keys.contains(key) {
            return None;
        }
        self.songs
            .lookup_data()
            .songs
            .into_iter()
            .find(|s| ddi_ui::state::room::song_key(s).as_deref() == Some(key))
    }

    /// `entries` added to `room`'s list as My songs adds songs (one, or a
    /// pack's at once), refused in the room's words; a fetched song's item
    /// kept for the room.
    fn add_entries(&mut self, room: &SharedRoom, entries: Vec<SongEntry>, cx: &mut Cx) {
        let originals = |e: &SongEntry| -> Vec<String> {
            e.charts
                .iter()
                .filter(|c| c.version.is_none())
                .map(|c| c.style.clone())
                .collect()
        };
        let playable: Vec<SongEntry> = entries
            .iter()
            .filter(|e| {
                let styles = originals(e);
                room.borrow()
                    .styles_refusal(styles.iter().map(String::as_str))
                    .is_none()
                    && !styles.is_empty()
            })
            .cloned()
            .collect();
        if playable.is_empty() {
            let styles: Vec<String> = entries.iter().flat_map(originals).collect();
            let why = room
                .borrow()
                .styles_refusal(styles.iter().map(String::as_str))
                .unwrap_or(Refusal::Chart(Unsupported::NoDigest));
            NoticeDialog::show_refusal(self.env.clone(), room, &why, cx);
            return;
        }
        let fresh: Vec<SongEntry> = {
            let r = room.borrow();
            playable
                .iter()
                .filter(|e| r.listed(e).is_none())
                .cloned()
                .collect()
        };
        let added = if playable.len() == 1 {
            room.borrow_mut().add_song(&playable[0]).map(|_| 1)
        } else {
            room.borrow_mut().add_pack(&playable)
        };
        let added = match added {
            // None of a pack's (all listed, or no room left): the room's
            // words for the first.
            Ok(0) => room.borrow_mut().add_song(&playable[0]).map(|_| 1),
            other => other,
        };
        match added {
            Ok(n) => {
                for e in fresh.iter().filter(|e| super::fetched::is_fetched(&e.id)) {
                    super::rooms::keep(e);
                }
                self.note = Some(Note::AddedToRoom { songs: n });
            }
            Err(why) => NoticeDialog::show_refusal(self.env.clone(), room, &why, cx),
        }
        self.changed();
    }

    /// A fetched item's songs added to the room: its level as the store
    /// has it (the source's, lowered by the item's), then as any song.
    fn add_fetched(&mut self, songs: Vec<FetchedSong>, cx: &mut Cx) {
        let Some(room) = self.room.clone() else {
            return;
        };
        let reach = songs
            .first()
            .and_then(|s| super::fetched::item_reach(s.key))
            .unwrap_or(Reach::Play);
        if let Some(p) = Self::refused_for(reach, Purpose::Room) {
            self.problem = Some(p);
            self.changed();
            return;
        }
        let refused = room.borrow().add_refusal();
        if let Some(why) = refused {
            NoticeDialog::show_refusal(self.env.clone(), &room, &why, cx);
            return;
        }
        // Each the library's copy where the library has its content (the
        // key the host made from what was fetched), else as fetched.
        let ids: Vec<String> = songs.iter().map(|s| s.id.clone()).collect();
        let found = crate::songs::found_data(&self.songs, String::new(), &ids).songs;
        let entries = found
            .into_iter()
            .map(|entry| {
                songs
                    .iter()
                    .find(|s| s.id == entry.id)
                    .and_then(|s| s.song_key.as_deref())
                    .and_then(|k| self.library_song(k))
                    .unwrap_or(entry)
            })
            .collect();
        self.add_entries(&room, entries, cx);
    }

    fn request(&mut self, source: &str, request: Request) -> Option<OpId> {
        let mut sources = self.songs.sources.borrow_mut();
        Some(sources.as_mut()?.host.request(source, request))
    }

    fn cancel(&mut self, op: OpId) {
        if let Some(s) = self.songs.sources.borrow_mut().as_mut() {
            s.host.cancel(op);
        }
    }

    /// What runs cancelled: the search, the fetch and the question.
    fn cancel_all(&mut self) {
        if let Some((op, _)) = self.search.take() {
            self.cancel(op);
        }
        if let Some(f) = self.fetching.take() {
            self.cancel(f.op);
        }
        if let Some(d) = self.describing.take() {
            self.cancel(d.op);
        }
        if let Some(o) = self.opening.take() {
            self.cancel(o.op);
        }
    }

    /// What the page said of the last thing done gone: its problem, the
    /// problem's details and its note.
    fn clear_said(&mut self) {
        self.problem = None;
        self.details = None;
        self.note = None;
    }

    /// A search of the chosen source for the field's text, from `cursor`.
    fn search_request(&self, cursor: Option<String>) -> Request {
        Request::Search {
            scope: None,
            query: self.query.trim().to_string(),
            filters: BTreeMap::new(),
            cursor,
            page_size: PAGE,
        }
    }

    /// A search of the chosen source from its first page.
    fn search_now(&mut self) {
        self.typed_at = None;
        self.dirty = false;
        if let Some((op, _)) = self.search.take() {
            self.cancel(op);
        }
        let Some(source) = self.chosen_id() else {
            return;
        };
        // A source reached by a work's address alone is never searched.
        if !self.asked_by(&source).1 {
            self.searched = false;
            self.changed();
            return;
        }
        self.results.clear();
        self.results_from = Some(source.clone());
        self.cursor = None;
        self.total = None;
        self.problem = None;
        self.details = None;
        self.searched = true;
        if self.folders().is_some_and(|f| f.is_empty()) {
            self.changed();
            return;
        }
        let op = self.request(&source, self.search_request(None));
        self.search = op.map(|op| (op, source));
        self.changed();
    }

    /// The next page of the last search.
    fn more(&mut self) {
        let (Some(source), Some(cursor)) = (self.results_from.clone(), self.cursor.take()) else {
            return;
        };
        if self.search.is_some() || self.chosen_id().as_ref() != Some(&source) {
            return;
        }
        let op = self.request(&source, self.search_request(Some(cursor)));
        self.search = op.map(|op| (op, source));
        self.changed();
    }

    /// Result `id` fetched from the source it is of, for `purpose`.
    fn fetch(&mut self, id: &str, purpose: Purpose) {
        if self.busy() {
            return;
        }
        let Some((item, source)) = self.result(id) else {
            return;
        };
        self.clear_said();
        // Checked at the press, not only by the button's absence.
        if let Some(p) = Self::refused_for(self.reach_of(&item), purpose) {
            self.problem = Some(p);
            return;
        }
        // For a room, an item fetched already in this run is used as it
        // is (it may be held: a song added before, then removed).
        if purpose == Purpose::Room {
            let key = ItemKey::of(&source, &item.id, item.revision.as_deref());
            let songs = super::fetched::store().and_then(|st| {
                let mut st = st.lock().ok()?;
                st.contains(key)
                    .then(|| st.songs(key).map(<[FetchedSong]>::to_vec))?
            });
            if let Some(songs) = songs.filter(|s| !s.is_empty()) {
                self.add = Some(songs);
                self.changed();
                return;
            }
        }
        let op = self.request(
            &source,
            Request::Fetch {
                item: item.id.clone(),
                revision: item.revision.clone(),
                size: item.size,
                reach: item.reach,
            },
        );
        if let Some(op) = op {
            self.fetching = Some(Fetching::new(op, source, item, purpose, None));
        }
        self.changed();
    }

    /// Something runs that a press waits for.
    fn busy(&self) -> bool {
        self.fetching.is_some()
            || self.importing.is_some()
            || self.describing.is_some()
            || self.opening.is_some()
    }

    /// The songs played before from source `source`, at most
    /// [`PLAYED_MAX`], and how many in all.
    fn played(&self, source: &str) -> Played {
        let Some(plays) = &self.plays else {
            return Default::default();
        };
        let mut kept = self.played_kept.borrow_mut();
        kept.at(plays.generation())
            .by_source
            .entry(source.to_string())
            .or_insert_with(|| read_played(plays, source))
            .clone()
    }

    /// The sources with songs played before, as [`History::origin_sources`]
    /// gives them, worked out once a history's generation.
    ///
    /// [`History::origin_sources`]: ddi_ui::state::history::History::origin_sources
    fn played_sources(&self, plays: &Plays) -> Vec<String> {
        let mut kept = self.played_kept.borrow_mut();
        kept.at(plays.generation())
            .sources
            .get_or_insert_with(|| read_sources(plays))
            .clone()
    }

    /// The chosen source's song played before, item `item`'s song `song`.
    fn played_row(&self, source: &str, item: &str, song: u32) -> Option<PlayedBefore> {
        self.played(source)
            .0
            .into_iter()
            .find(|r| r.origin.item == item && r.origin.song == song)
    }

    /// Song `song` of item `item` of the chosen source's played before,
    /// fetched again: its source asked what the item is now first.
    fn play_again(&mut self, item: &str, song: u32) {
        if self.busy() {
            return;
        }
        let Some(source) = self.chosen_id() else {
            return;
        };
        let Some(row) = self.played_row(&source, item, song) else {
            return;
        };
        if self
            .gone
            .contains(&(source.clone(), row.origin.item.clone()))
        {
            return;
        }
        self.clear_said();
        self.describe(source, row.origin, Purpose::Play);
    }

    /// Song `i` of the chosen source's played before added to the room the
    /// page was opened from, as a result is (`add_to_room`): its level,
    /// the room's own checks at the press, the library's copy where it has
    /// one, else fetched again first (and checked again once fetched).
    fn played_to_room(&mut self, item: &str, song: u32, cx: &mut Cx) {
        if self.busy() {
            return;
        }
        let (Some(room), Some(source)) = (self.room.clone(), self.chosen_id()) else {
            return;
        };
        let Some(row) = self.played_row(&source, item, song) else {
            return;
        };
        if self
            .gone
            .contains(&(source.clone(), row.origin.item.clone()))
        {
            return;
        }
        self.clear_said();
        if let Some(p) = Self::refused_for(self.source_reach(&source), Purpose::Room) {
            self.problem = Some(p);
            self.changed();
            return;
        }
        let refused = {
            let r = room.borrow();
            r.add_refusal()
                .or_else(|| r.styles_refusal([row.origin.chart.style.as_str()]))
        };
        if let Some(why) = refused {
            NoticeDialog::show_refusal(self.env.clone(), &room, &why, cx);
            return;
        }
        if let Some(song) = self.library_copy(row.digest) {
            self.add_entries(&room, vec![song], cx);
            return;
        }
        self.describe(source, row.origin, Purpose::Room);
    }

    /// The library's song (a bundled one first) with a chart of content
    /// `digest`, as the room's list is given it.
    fn library_copy(&self, digest: ddi_chart::ChartDigest) -> Option<SongEntry> {
        let id = crate::library::find_by_digest(digest)?;
        self.songs
            .lookup_data()
            .songs
            .into_iter()
            .find(|s| s.id == id)
    }

    /// How far source `id`'s songs may go by its own level (an item's may
    /// lower it, checked once fetched).
    fn source_reach(&self, id: &str) -> Reach {
        self.songs
            .sources
            .borrow()
            .as_ref()
            .map_or(Reach::Play, |s| s.reach(id))
    }

    /// Source `source` asked what item `origin` names is now, then fetched
    /// for `purpose`.
    fn describe(&mut self, source: String, origin: PlayOrigin, purpose: Purpose) {
        let op = self.request(
            &source,
            Request::Describe {
                item: origin.item.clone(),
            },
        );
        if let Some(op) = op {
            self.describing = Some(Describing {
                op,
                source,
                origin,
                purpose,
            });
        }
        self.changed();
    }

    /// A song played before fetched as `item` says it is now (its
    /// revision, size and level), said changed where its revision is not
    /// the one last played.
    fn fetch_again(&mut self, d: Describing, item: ItemMeta) {
        let changed = item.revision != d.origin.revision;
        let op = self.request(
            &d.source,
            Request::Fetch {
                item: d.origin.item.clone(),
                revision: item.revision.clone(),
                size: item.size,
                reach: item.reach,
            },
        );
        if let Some(op) = op {
            let item = ItemMeta {
                id: d.origin.item.clone(),
                title: if item.title.is_empty() {
                    d.origin.title.clone()
                } else {
                    item.title
                },
                ..item
            };
            self.fetching = Some(Fetching::new(
                op,
                d.source,
                item,
                d.purpose,
                Some((d.origin, changed)),
            ));
        }
    }

    /// Import from This computer: the song's folder added to the library's
    /// song folders where it is, nothing copied; said by its folder's name.
    fn import_in_place(&mut self, id: &str) {
        if self.busy() {
            return;
        }
        let Some((item, _)) = self.result(id) else {
            return;
        };
        self.clear_said();
        let listed = self.songs.folders();
        let found = self
            .songs
            .sources
            .borrow()
            .as_ref()
            .and_then(|s| s.this_computer.clone())
            .and_then(|t| t.in_place(&item.id, &listed));
        let name = |p: &std::path::Path| {
            p.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| p.display().to_string())
        };
        match found {
            Some(this_computer::InPlace::Add(path)) => {
                self.note = Some(Note::AddedFolder {
                    folder: name(&path),
                });
                self.songs.add_folders(vec![path]);
            }
            Some(this_computer::InPlace::Covered(path)) => {
                self.note = Some(Note::InFolders {
                    folder: name(&path),
                });
            }
            Some(this_computer::InPlace::Searched(_)) => {
                self.problem = Some(Problem::InSearchedFolder);
            }
            // Not known now (the page's list is older than what was read).
            None => self.problem = Some(Problem::NotFound),
        }
        self.changed();
    }

    fn add_folder(&mut self) {
        let picked = crate::os::pick(true);
        if picked.is_empty() {
            return;
        }
        let mut setting = super::Setting::load();
        for p in picked {
            if !setting.folders.contains(&p) {
                setting.folders.push(p);
            }
        }
        setting.save();
        self.set_folders(setting.folders);
    }

    fn remove_folder(&mut self, i: usize) {
        let mut setting = super::Setting::load();
        if i < setting.folders.len() {
            setting.folders.remove(i);
            setting.save();
            self.set_folders(setting.folders);
        }
    }

    fn set_folders(&mut self, folders: Vec<std::path::PathBuf>) {
        if let Some(t) = self
            .songs
            .sources
            .borrow()
            .as_ref()
            .and_then(|s| s.this_computer.clone())
        {
            t.set_folders(folders);
        }
        self.note = None;
        self.search_now();
    }

    /// Plugin `id` is off for the run because its program changed after
    /// the plugins folder was read.
    fn program_changed(&self, id: &str) -> bool {
        self.songs
            .sources
            .borrow()
            .as_ref()
            .is_some_and(|s| s.host.off_why(id) == Some(Stop::ProgramChanged))
    }

    /// What a failure of an operation of `source` is, in the page's
    /// words: off for the run because its program changed said so.
    fn problem_for(&self, source: Option<&str>, failure: &Failure) -> Option<Problem> {
        if matches!(failure, Failure::Host(HostFailure::OffForTheRun))
            && source.is_some_and(|s| self.program_changed(s))
        {
            Some(Problem::ProgramChanged)
        } else {
            Self::problem_of(failure)
        }
    }

    /// What a host failure is, in the page's words.
    fn problem_of(failure: &Failure) -> Option<Problem> {
        Some(match failure {
            Failure::Plugin { code, .. } => match code {
                FailCode::Cancelled => return None,
                FailCode::Busy => Problem::Busy,
                FailCode::InvalidInput | FailCode::UnsupportedInput => Problem::InvalidInput,
                FailCode::Unsupported => Problem::Unsupported,
                FailCode::NotFound | FailCode::Gone => Problem::NotFound,
                FailCode::RefusedBySource => Problem::Refused,
                FailCode::RateLimited => Problem::RateLimited,
                FailCode::Unreachable => Problem::Unreachable,
                FailCode::TooLarge => Problem::TooLarge,
                FailCode::UnreadableContent => Problem::Unreadable,
                FailCode::SourceChanged => Problem::Changed,
                FailCode::Internal => Problem::Failed,
            },
            Failure::Host(h) => match h {
                HostFailure::Cancelled => return None,
                HostFailure::NotInstalled | HostFailure::SwitchedOff => Problem::SwitchedOff,
                HostFailure::OffForTheRun => Problem::OffForTheRun,
                HostFailure::Unsupported => Problem::Unsupported,
                HostFailure::Busy => Problem::Busy,
                HostFailure::Start(_) => Problem::NotStarted,
                HostFailure::TimedOut => Problem::TimedOut,
                HostFailure::Crashed => Problem::Crashed,
                HostFailure::Misbehaved(_) => Problem::Misbehaved,
                HostFailure::Incompatible { plugin_newer: true } => Problem::NeedsNewerGame,
                HostFailure::Incompatible {
                    plugin_newer: false,
                } => Problem::TooOld,
                HostFailure::TooLarge => Problem::TooLarge,
                HostFailure::Unreadable(_) => Problem::Unreadable,
                HostFailure::Stopped => Problem::Stopped,
            },
        })
    }

    /// The words worth a Details fold: the source's own, the host's why,
    /// the diagnostics' tail (data).
    fn details_of(failure: &Failure, diagnostics: Option<&str>) -> Option<String> {
        let own = match failure {
            Failure::Plugin { detail, .. } => detail.clone(),
            Failure::Host(HostFailure::Start(why) | HostFailure::Misbehaved(why)) => {
                Some(why.clone())
            }
            Failure::Host(HostFailure::Unreadable(why)) => Some(
                why.iter()
                    .map(|(dir, f)| {
                        ddi_ui::screens::import_report::line(dir.as_str(), f)
                            .as_str()
                            .to_string()
                    })
                    .collect::<Vec<_>>()
                    .join("\n"),
            ),
            Failure::Host(_) => None,
        };
        let tail = diagnostics.map(|d| {
            let lines: Vec<&str> = d.lines().collect();
            lines[lines.len().saturating_sub(12)..].join("\n")
        });
        match (own, tail) {
            (Some(a), Some(b)) if !b.trim().is_empty() => Some(format!("{a}\n{b}")),
            (Some(a), _) => Some(a),
            (None, b) => b.filter(|b| !b.trim().is_empty()),
        }
    }

    /// The host's answers taken.
    fn take_events(&mut self) {
        loop {
            let event = {
                let mut sources = self.songs.sources.borrow_mut();
                let Some(s) = sources.as_mut() else {
                    return;
                };
                match s.next_event() {
                    Some(e) => e,
                    None => return,
                }
            };
            self.on_event(event);
        }
    }

    fn on_event(&mut self, event: Event) {
        let search = self.search.as_ref().map(|(op, _)| *op);
        let fetch = self.fetching.as_ref().map(|f| f.op);
        let describe = self.describing.as_ref().map(|d| d.op);
        let open = self.opening.as_ref().map(|o| o.op);
        match event {
            Event::Opened { op, scope, title } if Some(op) == open => {
                if let Some(o) = self.opening.take() {
                    let language = ddi_l10n::current().tag;
                    self.opened(o, scope, title.map(|t| t.get(language).to_string()));
                }
                self.changed();
            }
            Event::Failed {
                op,
                failure,
                diagnostics,
            } if Some(op) == open => {
                let Some(o) = self.opening.take() else {
                    return;
                };
                self.problem = self.problem_for(Some(&o.source), &failure);
                self.details = self
                    .problem
                    .and_then(|_| Self::details_of(&failure, diagnostics.as_deref()));
                self.changed();
            }
            Event::Item { op, item } if Some(op) == describe => {
                if let Some(d) = self.describing.take() {
                    self.fetch_again(d, item);
                }
                self.changed();
            }
            Event::Failed { op, failure, .. } if Some(op) == describe => {
                let Some(d) = self.describing.take() else {
                    return;
                };
                let gone = failure.is_gone();
                let unsupported = matches!(
                    failure,
                    Failure::Host(HostFailure::Unsupported)
                        | Failure::Plugin {
                            code: FailCode::Unsupported,
                            ..
                        }
                );
                if gone {
                    self.gone.insert((d.source.clone(), d.origin.item.clone()));
                } else if unsupported {
                    // No metadata: fetched by the revision last played,
                    // held to the level it had then (never raised: the
                    // host would store it at its source's own).
                    let item = ItemMeta {
                        id: d.origin.item.clone(),
                        title: d.origin.title.clone(),
                        revision: d.origin.revision.clone(),
                        reach: super::fetched::reach_played(&d.origin),
                        ..ItemMeta::default()
                    };
                    self.fetch_again(d, item);
                } else {
                    self.problem = self.problem_for(Some(&d.source), &failure);
                }
                self.changed();
            }
            Event::Results { op, items } if Some(op) == search => {
                self.results.extend(items);
                self.changed();
            }
            Event::Done { op, cursor, total } if Some(op) == search => {
                self.search = None;
                self.cursor = cursor;
                self.total = total;
                let cut = self
                    .songs
                    .sources
                    .borrow()
                    .as_ref()
                    .and_then(|s| s.this_computer.as_ref().map(|t| t.cut()))
                    .unwrap_or(false);
                if cut && self.results_from.as_deref() == Some(this_computer::ID) {
                    self.note = Some(Note::Partial);
                }
                self.changed();
            }
            Event::Failed {
                op,
                failure,
                diagnostics,
            } if Some(op) == search || Some(op) == fetch => {
                // Off because its program changed: said so.
                let source = if Some(op) == search {
                    self.search.as_ref().map(|(_, s)| s.clone())
                } else {
                    self.fetching.as_ref().map(|f| f.source.clone())
                };
                let problem = self.problem_for(source.as_deref(), &failure);
                if Some(op) == search {
                    self.search = None;
                } else if let Some(f) = self.fetching.take()
                    && let Some((origin, _)) = f.again
                    && failure.is_gone()
                {
                    // A song played before its source no longer has.
                    self.gone.insert((f.source, origin.item));
                }
                self.problem = problem;
                self.details = self
                    .problem
                    .and_then(|_| Self::details_of(&failure, diagnostics.as_deref()));
                if !failure.is_cancelled() {
                    ddi_log::warn!(
                        target: "ddi::sources",
                        operation = %op,
                        failure = super::said::failure(&failure),
                        "an operation failed"
                    );
                }
                self.changed();
            }
            Event::Progress {
                op,
                step,
                done,
                total,
                ..
            } if Some(op) == fetch => {
                if let Some(f) = &mut self.fetching {
                    f.step = Some(match step {
                        HostStep::Resolving => Step::Resolving,
                        HostStep::Searching => Step::Searching,
                        HostStep::Downloading => Step::Downloading,
                        HostStep::Reading => Step::Reading,
                        HostStep::Converting => Step::Converting,
                        HostStep::ConvertingMusic => Step::ConvertingMusic,
                        HostStep::WorkingOutTiming => Step::WorkingOutTiming,
                        HostStep::MakingPictures => Step::MakingPictures,
                        HostStep::Checking => Step::Checking,
                        HostStep::ComparingCharts => Step::ComparingCharts,
                        HostStep::Saving => Step::Saving,
                    });
                    f.done = done;
                    f.total = total;
                }
                self.changed();
            }
            // Kept in the plugin's own store (`managed`): its songs are in
            // the library once their store is read, whatever the press
            // was for (playing them from the list, adding them to a room:
            // round DN3's).
            Event::Kept {
                op,
                plugin,
                songs,
                unchanged,
            } if Some(op) == fetch => {
                let Some(f) = self.fetching.take() else {
                    return;
                };
                self.imported.insert((f.source, f.item.id));
                self.note = Some(Note::Imported {
                    songs: songs.len(),
                    unchanged: unchanged.len(),
                });
                // Every song of it brought back where the player had
                // hidden it, as importing does.
                self.songs
                    .show_kept(&plugin, songs.into_iter().chain(unchanged).collect());
                self.changed();
            }
            Event::Fetched { op, key, songs, .. } if Some(op) == fetch => {
                let Some(f) = self.fetching.take() else {
                    return;
                };
                if f.again.as_ref().is_some_and(|(_, changed)| *changed) {
                    self.note = Some(Note::Changed);
                }
                match f.purpose {
                    Purpose::Play => self.show = Some((self.source_name(&f.source), songs)),
                    Purpose::Import => self.import(f, key, songs),
                    Purpose::Room => self.add = Some(songs),
                }
                self.changed();
            }
            Event::Stopped {
                plugin, why, off, ..
            } => {
                // Said in a record where it happened
                // (`Sources::poll_events`).
                if off {
                    self.off.insert(plugin.clone(), off_problem(&why));
                }
                self.changed();
            }
            _ => {}
        }
    }

    /// An item fetched for Import: written into the library on a thread,
    /// where the level the store keeps for it allows keeping it.
    fn import(&mut self, f: Fetching, key: ItemKey, songs: Vec<FetchedSong>) {
        let reach = super::fetched::item_reach(key).unwrap_or(Reach::Play);
        if let Some(p) = Self::refused_for(reach, Purpose::Import) {
            self.problem = Some(p);
            return;
        }
        let Some(files) = super::fetched::files(key.0) else {
            self.problem = Some(Problem::ImportFailed);
            return;
        };
        let title = f.item.title.clone();
        let (source, item, revision) = (f.source, f.item.id, f.item.revision);
        let wake = self.songs.wake.borrow().clone();
        let (s, i) = (source.clone(), item.clone());
        let done = crate::os::background("ddi-source-import", wake, move || {
            super::import::import(&s, &i, revision.as_deref(), &songs, &files)
        });
        self.songs.source_imports.borrow_mut().start(key, done);
        self.importing = Some(Importing {
            title,
            source,
            item,
            key,
        });
    }

    /// The page's import ended (with the sources, which read the library
    /// again): said here.
    fn poll_import(&mut self) {
        self.songs.poll_source_imports();
        let Some(key) = self.importing.as_ref().map(|i| i.key) else {
            return;
        };
        let Some(got) = self.songs.source_imports.borrow_mut().take(key) else {
            return;
        };
        let Some(importing) = self.importing.take() else {
            return;
        };
        if got.is_ok() {
            self.imported
                .insert((importing.source.clone(), importing.item.clone()));
        }
        match got {
            Ok(n) => {
                self.note = Some(Note::Imported {
                    songs: n,
                    unchanged: 0,
                })
            }
            Err(super::import::ImportError::Refused(reach)) => {
                self.problem = Self::refused_for(reach, Purpose::Import);
            }
            Err(super::import::ImportError::Failed(e)) => {
                ddi_log::warn!(target: "ddi::sources", "a song was not imported");
                self.problem = Some(Problem::ImportFailed);
                self.details = Some(e);
            }
        }
        self.changed();
    }
}

impl Finder {
    /// What a song played before (its chart `digest`, its source's level
    /// `reach`) offers the room the page was opened from: not for rooms
    /// below `rooms`; in the room where an entry of its list has that
    /// chart; else Add.
    fn played_offer(&self, digest: ddi_chart::ChartDigest, reach: Reach) -> RoomOffer {
        let Some(room) = &self.room else {
            return RoomOffer::None;
        };
        if !reach.rooms() {
            return RoomOffer::NotForRooms;
        }
        let chart = ddi_room::ChartKey::new(digest.to_string());
        let room = room.borrow();
        if room
            .state()
            .songs
            .entries
            .iter()
            .any(|e| e.chart(&chart).is_some())
        {
            RoomOffer::InRoom
        } else {
            RoomOffer::Add
        }
    }

    /// The songs played before: the chosen source's, then those of the
    /// sources with plays that are not on now (`offered` the sources on).
    fn played_sections(&self, offered: &[(String, Option<String>)]) -> Vec<PlayedSection> {
        let Some(plays) = &self.plays else {
            return Vec::new();
        };
        let chosen = self.chosen_id();
        let percent = ddi_ui::state::settings::Settings::cached().ddi_percent();
        let section = |id: &str, name: SourceName, state: PlayedState, chosen: bool| {
            let (rows, total) = self.played(id);
            let reach = self.source_reach(id);
            PlayedSection {
                id: id.to_string(),
                source: name,
                chosen,
                unlisted: total - rows.len(),
                rows: rows
                    .iter()
                    .map(|r| {
                        let gone = self.gone.contains(&(id.to_string(), r.origin.item.clone()));
                        PlayedView {
                            item: r.origin.item.clone(),
                            song: r.origin.song,
                            reach: super::shown_reach(reach),
                            room: self.played_offer(r.digest, reach),
                            ..played_view(r, if gone { PlayedState::Gone } else { state }, percent)
                        }
                    })
                    .collect(),
            }
        };
        let mut out = Vec::new();
        if let Some(id) = &chosen {
            let name = offered
                .iter()
                .find(|(i, _)| i == id)
                .and_then(|(_, n)| n.clone())
                .map_or(SourceName::ThisComputer, SourceName::Plugin);
            out.push(section(id, name, PlayedState::Ready, true));
        }
        let sources = self.played_sources(plays);
        let installed = self.songs.sources.borrow();
        for id in sources {
            if offered.iter().any(|(i, _)| *i == id) {
                continue;
            }
            let plugin = installed
                .as_ref()
                .and_then(|s| s.host.plugins().find(|p| p.id() == id).cloned());
            let (name, state) = if id == this_computer::ID {
                (SourceName::ThisComputer, PlayedState::SourceOff)
            } else if let Some(p) = plugin {
                let language = ddi_l10n::current().tag;
                (
                    SourceName::Plugin(p.manifest.name.get(language).to_string()),
                    PlayedState::SourceOff,
                )
            } else {
                (SourceName::Plugin(id.clone()), PlayedState::NotInstalled)
            };
            out.push(section(&id, name, state, false));
        }
        out
    }
}

/// A song played before as the page's row.
fn played_view(
    r: &ddi_ui::state::history::PlayedBefore,
    state: PlayedState,
    percent: bool,
) -> PlayedView {
    use ddi_ui::state::history as h;
    let c = &r.origin.chart;
    let style: String = ddi_ui::screens::data::style_name(&c.style, &c.style).into();
    PlayedView {
        title: r.origin.title.clone(),
        artist: r.origin.artist.clone(),
        chart: ddi_ui::screens::prompt::chart_line(c.difficulty, c.meter, &style),
        best: r.best.as_ref().map(|b| {
            let grade = h::list_grade(&b.grade);
            let score = h::score_text_as(&b.score, percent);
            if grade.is_empty() {
                score
            } else {
                format!("{score} {grade}")
            }
        }),
        when: h::local_time(
            r.last_played,
            crate::play::replays::tz_minutes(r.last_played),
        ),
        state,
        ..PlayedView::default()
    }
}

impl FindModel for Finder {
    fn version(&self) -> u64 {
        self.version
    }

    fn view(&self) -> FindView {
        let offered = self.offered();
        let asked = self
            .chosen_id()
            .map_or((false, true), |id| self.asked_by(&id));
        let sources = offered
            .iter()
            .map(|(id, name)| SourceView {
                id: id.clone(),
                name: match name {
                    Some(n) => SourceName::Plugin(n.clone()),
                    None => SourceName::ThisComputer,
                },
                problem: self.off.get(id).copied(),
            })
            .collect();
        let source = self.results_from.clone().unwrap_or_default();
        let results = self
            .results
            .iter()
            .map(|r| ResultView {
                id: r.id.clone(),
                title: r.title.clone(),
                tags: tags(r),
                // The same song by its charts, or this item imported.
                in_library: r
                    .song_key
                    .as_ref()
                    .is_some_and(|k| self.library_keys.contains(k))
                    || self.imported.contains(&(source.clone(), r.id.clone())),
                reach: super::shown_reach(self.reach_of(r)),
                room: self.room_offer(r),
            })
            .collect();
        let busy = if let Some(o) = &self.opening {
            Some(Busy::Fetching {
                title: o.address.clone(),
                step: Some(Step::Resolving),
                done: None,
                total: None,
            })
        } else if let Some(i) = &self.importing {
            Some(Busy::Importing {
                title: i.title.clone(),
            })
        } else if let Some(d) = &self.describing {
            Some(Busy::Fetching {
                title: d.origin.title.clone(),
                step: Some(Step::Resolving),
                done: None,
                total: None,
            })
        } else if let Some(f) = &self.fetching {
            Some(Busy::Fetching {
                title: f.item.title.clone(),
                step: f.step,
                done: f.done,
                total: f.total,
            })
        } else {
            self.search.as_ref().map(|_| Busy::Searching)
        };
        FindView {
            sources,
            chosen: self
                .chosen_id()
                .and_then(|c| offered.iter().position(|(id, _)| *id == c))
                .unwrap_or(0),
            folders: self
                .folders()
                .map(|f| f.iter().map(|p| p.display().to_string()).collect()),
            query: self.query.clone(),
            searched: self.searched,
            results,
            total: self.total,
            more: self.cursor.is_some(),
            busy,
            problem: self.problem,
            details: self.details.clone(),
            note: self.note.clone(),
            room: self.room.is_some(),
            played: self.played_sections(&offered),
            played_reading: self.plays.is_some() && crate::history::reading(),
            address: asked.0.then(|| self.address.clone()),
            no_search: !asked.1,
        }
    }

    fn press(&mut self, press: FindPress, cx: &mut Cx) {
        match press {
            FindPress::Source(id) => {
                if self.chosen.as_ref() != Some(&id) && self.offered().iter().any(|(i, _)| *i == id)
                {
                    self.chosen = Some(id);
                    self.note = None;
                    self.search_now();
                }
            }
            FindPress::AddFolder => self.add_folder(),
            FindPress::RemoveFolder(i) => self.remove_folder(i),
            FindPress::Search => {
                self.note = None;
                self.search_now();
            }
            FindPress::More => self.more(),
            FindPress::ImportAddress => self.open_address(),
            FindPress::Play(id) => self.fetch(&id, Purpose::Play),
            FindPress::Import(id) if self.results_from.as_deref() == Some(this_computer::ID) => {
                self.import_in_place(&id)
            }
            FindPress::Import(id) => self.fetch(&id, Purpose::Import),
            FindPress::Played { item, song } => self.play_again(&item, song),
            FindPress::PlayedToRoom { item, song } => self.played_to_room(&item, song, cx),
            FindPress::AddToRoom(id) => self.add_to_room(&id, cx),
            FindPress::Cancel => self.cancel_all(),
        }
        self.changed();
    }

    fn typed(&mut self, query: String) {
        if query != self.query {
            self.query = query;
            self.dirty = true;
            self.typed_at = None;
            // A new search of the player's own (the field changed, Search
            // pressed, another source or folder): what the page said of
            // the last one goes. Never the search the page starts by
            // itself as it opens, which a fetch may finish before: on a
            // fast machine it took "This song changed at its source"
            // away as soon as it was said (2026-11-27, every CI job).
            self.note = None;
        }
    }

    fn typed_address(&mut self, address: String) {
        if address != self.address {
            self.address = address;
            self.note = None;
        }
    }

    fn tick(&mut self, cx: &mut Cx) {
        self.offered_changed();
        self.take_events();
        self.poll_import();
        self.library_changed();
        // A play kept (or judged again): the songs played before.
        let generation = self.plays.as_ref().map_or(0, |p| p.generation());
        if generation != self.plays_seen {
            self.plays_seen = generation;
            self.changed();
        }
        // The field searched once it rests.
        if self.dirty {
            let now = cx.time();
            match self.typed_at {
                None => self.typed_at = Some(now),
                Some(at) if now - at >= REST_S => self.search_now(),
                Some(_) => {}
            }
        }
        // The room's list moved (an entry added, removed): "In the room".
        if let Some(room) = &self.room {
            let v = room.borrow().version();
            if v != self.room_seen {
                self.room_seen = v;
                self.changed();
            }
        }
        if let Some(songs) = self.add.take() {
            self.add_fetched(songs, cx);
        }
        if let Some((source, songs)) = self.show.take() {
            let ids: Vec<String> = songs.iter().map(|s| s.id.clone()).collect();
            let screen =
                crate::songs::found_screen(&self.env, &self.songs, self.sound.clone(), source, ids);
            cx.push(screen);
        }
    }

    fn leave(&mut self, _cx: &mut Cx) {
        self.cancel_all();
    }
}

/// A result's line under its title, as tags: its artist and pack as the
/// source states them (data), its charts.
fn tags(r: &ItemMeta) -> Vec<String> {
    use ddi_l10n::UiText;
    let mut out: Vec<String> = Vec::new();
    for t in [r.artist.as_deref(), r.pack.as_deref()]
        .into_iter()
        .flatten()
    {
        if !t.is_empty() {
            out.push(UiText::data(t).into());
        }
    }
    out.extend(
        r.charts
            .iter()
            .take(6)
            .map(|c| ddi_ui::screens::find_songs::chart_tag(&c.style, c.meter)),
    );
    out
}

/// The Find songs page on `origin`'s source, its song (a play of the
/// play history, `ddi_ui::screens::history`) asked of the source and
/// fetched again to be played, as its "Played before" row's Play does:
/// the page says how it goes. Only where that source is on now.
pub fn play_again_screen(
    env: &Env,
    songs: &Rc<Songs>,
    sound: Option<SharedPlayer>,
    origin: PlayOrigin,
) -> Option<ddi_ui::screens::find_songs::FindScreen> {
    let mut finder = Finder::new(env.clone(), songs.clone(), sound, None);
    if !finder.offered().iter().any(|(id, _)| *id == origin.source) {
        return None;
    }
    finder.chosen = Some(origin.source.clone());
    finder.describe(origin.source.clone(), origin, Purpose::Play);
    let model = Rc::new(RefCell::new(finder));
    Some(ddi_ui::screens::find_songs::screen(env.clone(), model))
}

/// The Find songs page over `songs`' sources; opened from online room
/// `room` (its More, stage 3), what it finds added to the room's list.
pub fn screen(
    env: &Env,
    songs: &Rc<Songs>,
    sound: Option<SharedPlayer>,
    room: Option<SharedRoom>,
) -> ddi_ui::screens::find_songs::FindScreen {
    let model = Rc::new(RefCell::new(Finder::new(
        env.clone(),
        songs.clone(),
        sound,
        room,
    )));
    ddi_ui::screens::find_songs::screen(env.clone(), model)
}
