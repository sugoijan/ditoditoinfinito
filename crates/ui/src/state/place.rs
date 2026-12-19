//! Where the song list was (plan `ui-core`, P12): the open pack,
//! the song and chart, the scroll, the search. Browsing is kept between runs
//! under `ddi.menu.v1` in local storage; search is kept only for the session
//! (the web's `sessionStorage`, per tab, surviving a play and a reload);
//! storage can be unavailable, and the list then starts fresh.

use ddi_platform::storage::{self, Area};
use serde::{Deserialize, Serialize};

/// Where the place is kept.
pub const KEY: &str = "ddi.menu.v1";

/// Where a multiplayer room's song select was (the picker's own list,
/// plan `song-navigation`, "In a room"): its own place, kept for
/// the session only (the web's `sessionStorage`, surviving a stage's
/// routes and a reload; desktop's run), never singleplayer's.
pub const ROOM_KEY: &str = "ddi.room.menu.v1";

/// Where the song list was.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MenuPlace {
    /// Whether `open` was ever set (false before the first visit).
    pub known: bool,
    /// Key of the open pack ([`pack_key`]), `None` when all are closed.
    pub open: Option<String>,
    /// Song and chart index last selected.
    pub chart: Option<(String, usize)>,
    /// How far the list was scrolled (the web page's `scrollY`).
    pub scroll: f64,
    /// What the search field held, and the text the search shown was run
    /// on (short text is not searched until asked).
    pub search: String,
    pub searched: String,
    /// Song select (step 6.2): the song shown, the style (its id) and the
    /// packs closed (by name, the bundled songs by [`CLOSED_BUNDLED`];
    /// `None` before the first visit).
    pub song: Option<String>,
    pub style: Option<String>,
    pub closed: Option<Vec<String>>,
    /// The difficulty the player chose (its name), which only their own
    /// choice of a chart changes: a song without it shows the closest
    /// chart and leaves it as it is. `None`: a place kept before it was
    /// (the chart last selected says it, once).
    pub difficulty: Option<String>,
}

impl MenuPlace {
    /// Apply a committed selection from either shell.
    pub fn remember(&mut self, place: &crate::screens::select::SelectPlace) {
        let open = place.open.clone();
        if place.song.is_some() || self.open != open {
            self.song = place.song.clone();
            self.chart = place
                .song
                .as_ref()
                .zip(place.chart)
                .map(|(s, c)| (s.clone(), c));
        }
        self.known = true;
        self.open = open;
        self.style = Some(place.style.clone());
        if let Some(d) = place.difficulty {
            self.difficulty = Some(d.name().to_string());
        }
        self.search = place.search.clone();
        self.searched = place.search.clone();
        self.closed = Some(
            place
                .closed
                .iter()
                .map(|p| p.as_deref().unwrap_or(CLOSED_BUNDLED).to_string())
                .collect(),
        );
    }

    /// Whether the pack named `name` (`None`: the bundled songs) was
    /// closed.
    pub fn is_closed(&self, name: Option<&str>) -> bool {
        let name = name.unwrap_or(CLOSED_BUNDLED);
        self.closed
            .as_ref()
            .is_some_and(|c| c.iter().any(|n| n == name))
    }

    pub fn load() -> MenuPlace {
        storage::load(Area::Session, KEY)
            .or_else(|| storage::load(Area::Local, KEY))
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let _ = storage::save(Area::Session, KEY, self);
        // Searching must not replace the position to resume in a new run.
        if self.search.trim().is_empty() {
            let _ = storage::save(Area::Local, KEY, self);
        }
    }

    /// A room's song select's place: where the last room's was this
    /// session, else where singleplayer's is (the first room starts there).
    pub fn load_room() -> MenuPlace {
        storage::load(Area::Session, ROOM_KEY).unwrap_or_else(MenuPlace::load)
    }

    /// Keeps a room's place for the session ([`ROOM_KEY`]).
    pub fn save_room(&self) {
        let _ = storage::save(Area::Session, ROOM_KEY, self);
    }
}

/// A room's song select's committed `report` (the picker's own list):
/// remembered in `place` and kept as the room's, never singleplayer's place
/// or the settings' style.
pub fn apply_room(report: &crate::screens::select::SelectPlace, place: &mut MenuPlace) {
    let before = place.clone();
    place.remember(report);
    if *place != before {
        place.save_room();
    }
}

/// A room's pick (`song`'s chart `chart`): the room's place keeps it
/// selected, as singleplayer's play keeps the song played, whatever the
/// screen had told before the press.
pub fn room_picked(song: &str, chart: usize) {
    let mut place = MenuPlace::load_room();
    place.known = true;
    place.song = Some(song.to_string());
    place.chart = Some((song.to_string(), chart));
    place.save_room();
}

/// Song select's committed `report` in either shell: remembered in `place`,
/// its style kept as the settings' (the play's bindings and Options' field
/// preview follow it), each saved only when it changed.
pub fn apply(
    report: &crate::screens::select::SelectPlace,
    place: &mut MenuPlace,
    settings: &mut crate::state::settings::Settings,
) {
    let before = place.clone();
    place.remember(report);
    if *place != before {
        place.save();
    }
    if !report.style.is_empty() && settings.style != report.style {
        settings.style = report.style.clone();
        settings.save();
    }
}

/// The play history's "Go to the song" (`screens::history`): song
/// select's place moved to `song`'s chart `chart` (its index in the
/// song) in `style`, its pack `pack` (`None`: the bundled songs) opened
/// and the search cleared, so that song select opens on it, as both
/// shells build it from the place.
pub fn go_to(place: &mut MenuPlace, song: &str, chart: usize, pack: Option<&str>, style: &str) {
    place.known = true;
    place.song = Some(song.to_string());
    place.chart = Some((song.to_string(), chart));
    place.open = Some(pack_key(pack));
    place.style = Some(style.to_string());
    place.search.clear();
    place.searched.clear();
    let name = pack.unwrap_or(CLOSED_BUNDLED);
    place
        .closed
        .get_or_insert_with(Vec::new)
        .retain(|n| !same_pack(n, name));
}

/// How the closed packs kept by earlier runs name the bundled songs (a
/// saved value: a pack of this name shares their closing).
pub const CLOSED_BUNDLED: &str = "Bundled songs";

/// Key of a group of the list: the bundled songs or an imported pack
/// (packs are told apart ignoring case), or the favorites' pack
/// ([`FAVORITES_KEY`]).
pub fn pack_key(pack: Option<&str>) -> String {
    match pack {
        None => "bundled".into(),
        Some(FAVORITES_PACK) => FAVORITES_KEY.into(),
        Some(p) => format!("pack:{}", p.to_lowercase()),
    }
}

/// The favorites' pack's name among song select's packs
/// (plan `song-navigation`, "Favorites"): a pack of the screen's
/// own at the top of the list, never a library's (no folder's name holds
/// U+0001), shown by its message (`select-pack-favorites`).
pub const FAVORITES_PACK: &str = "\u{1}favorites";

/// The favorites' pack's key ([`pack_key`]): the place's open pack when it
/// is the one open.
pub const FAVORITES_KEY: &str = "favorites";

/// Whether the pack named `name` is the favorites' pack.
pub fn is_favorites(name: Option<&str>) -> bool {
    name == Some(FAVORITES_PACK)
}

/// An online room's My songs on desktop: the songs a song source fetched
/// in this run and not imported (plan `source-plugins`, stage
/// 3), a pack of the screen's own as the favorites' is, shown by its
/// message (`sources-pack-fetched`), never a song's real pack (what the
/// room is told of a song added from it says none, [`own_pack`]).
pub const FETCHED_PACK: &str = "\u{1}fetched";

/// Whether `name` is a pack of the screen's own (the favorites', the
/// fetched songs'), never a library's: no folder's name holds U+0001.
pub fn own_pack(name: &str) -> bool {
    name.starts_with('\u{1}')
}

/// Whether `a` and `b` name the same pack: equal ignoring case, as song
/// select groups packs (`select_view::select_data`, by `str::to_lowercase`),
/// so "Ünïcode" and "üNÏCODE" are one pack here too.
pub fn same_pack(a: &str, b: &str) -> bool {
    a == b || a.to_lowercase() == b.to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::rc::Rc;

    #[test]
    fn browsing_survives_a_new_session_but_search_does_not_replace_it() {
        storage::install(Rc::new(storage::MemoryStore::default()));
        let mut place = MenuPlace::default();
        let mut selection = crate::screens::select::SelectPlace {
            song: Some("u-song".into()),
            chart: Some(2),
            style: "dance-single".into(),
            open: Some(pack_key(Some("My Pack"))),
            closed: vec![None],
            ..Default::default()
        };
        place.remember(&selection);
        place.save();
        selection.search = "another song".into();
        selection.song = Some("other".into());
        place.remember(&selection);
        place.save();
        assert_eq!(
            MenuPlace::load().search,
            "another song",
            "same tab keeps its search"
        );
        storage::remove(Area::Session, KEY);
        let resumed = MenuPlace::load();
        assert_eq!(resumed.song.as_deref(), Some("u-song"));
        assert_eq!(resumed.chart, Some(("u-song".into(), 2)));
        assert_eq!(resumed.open.as_deref(), Some("pack:my pack"));
        assert!(resumed.search.is_empty());
        assert_eq!(resumed.closed, Some(vec![CLOSED_BUNDLED.into()]));
        assert!(resumed.is_closed(None) && !resumed.is_closed(Some("My Pack")));
    }

    /// The difficulty chosen is kept as the screen reports it, beside the
    /// chart shown (which may be another, the closest the song has); a
    /// report without one leaves it, and a place kept before it was reads
    /// with none.
    #[test]
    fn the_difficulty_chosen_is_kept_beside_the_chart_shown() {
        use crate::screens::data::Difficulty;
        let mut place = MenuPlace::default();
        let mut report = crate::screens::select::SelectPlace {
            song: Some("u-song".into()),
            chart: Some(2),
            style: "dance-single".into(),
            difficulty: Some(Difficulty::Challenge),
            ..Default::default()
        };
        place.remember(&report);
        assert_eq!(place.difficulty.as_deref(), Some("Challenge"));
        assert_eq!(place.chart, Some(("u-song".into(), 2)));
        report.difficulty = None;
        report.chart = Some(1);
        place.remember(&report);
        assert_eq!(place.difficulty.as_deref(), Some("Challenge"));
        let old: MenuPlace =
            serde_json::from_str(r#"{"known":true,"song":"u-song","chart":["u-song",2]}"#).unwrap();
        assert_eq!(old.difficulty, None);
        let kept = serde_json::to_string(&place).unwrap();
        assert_eq!(serde_json::from_str::<MenuPlace>(&kept).unwrap(), place);
    }

    #[test]
    fn a_committed_place_keeps_its_style_as_the_settings_and_saves_changes_only() {
        use crate::state::settings::{KEY as SETTINGS, Settings};
        storage::install(Rc::new(storage::MemoryStore::default()));
        let (mut place, mut settings) = (MenuPlace::default(), Settings::default());
        let report = crate::screens::select::SelectPlace {
            song: Some("u-song".into()),
            chart: Some(1),
            style: "dance-double".into(),
            ..Default::default()
        };
        apply(&report, &mut place, &mut settings);
        assert_eq!(settings.style, "dance-double");
        assert_eq!(MenuPlace::load(), place);
        assert!(storage::get(Area::Local, SETTINGS).is_some());
        // The same place again: nothing is written.
        storage::remove(Area::Session, KEY);
        storage::remove(Area::Local, KEY);
        storage::remove(Area::Local, SETTINGS);
        apply(&report, &mut place, &mut settings);
        assert!(storage::get(Area::Session, KEY).is_none());
        assert!(storage::get(Area::Local, SETTINGS).is_none());
        // No style reported: the settings' stays.
        apply(
            &crate::screens::select::SelectPlace::default(),
            &mut place,
            &mut settings,
        );
        assert_eq!(settings.style, "dance-double");
    }

    /// A room's song select has a place of its own for the session: the
    /// first room starts at singleplayer's, a room's moves and picks never
    /// move singleplayer's or the settings' style, and the next room (the
    /// web's room page after a stage, a reload) starts where it was.
    #[test]
    fn a_rooms_place_is_its_own_for_the_session() {
        use crate::state::settings::{KEY as SETTINGS, Settings};
        storage::install(Rc::new(storage::MemoryStore::default()));
        let (mut solo, mut settings) = (MenuPlace::default(), Settings::default());
        let report = crate::screens::select::SelectPlace {
            song: Some("solo".into()),
            chart: Some(1),
            style: "dance-double".into(),
            open: Some(pack_key(Some("Solo Pack"))),
            ..Default::default()
        };
        apply(&report, &mut solo, &mut settings);
        storage::remove(Area::Local, SETTINGS);
        // The first room: singleplayer's place.
        let mut room = MenuPlace::load_room();
        assert_eq!(room, solo);
        let moved = crate::screens::select::SelectPlace {
            song: Some("room-song".into()),
            chart: Some(2),
            style: "dance-single".into(),
            open: Some(pack_key(Some("Room Pack"))),
            search: "room".into(),
            closed: vec![None],
            difficulty: None,
        };
        apply_room(&moved, &mut room);
        room_picked("picked", 3);
        assert_eq!(MenuPlace::load(), solo, "singleplayer's stays");
        assert!(storage::get(Area::Local, SETTINGS).is_none(), "the style too");
        assert!(storage::get(Area::Local, ROOM_KEY).is_none(), "the session's");
        let again = MenuPlace::load_room();
        assert_eq!(again.song.as_deref(), Some("picked"));
        assert_eq!(again.chart, Some(("picked".into(), 3)));
        assert_eq!(again.open.as_deref(), Some("pack:room pack"));
        assert_eq!((again.search.as_str(), again.style.as_deref()), ("room", Some("dance-single")));
    }

    #[test]
    fn headers_keep_the_last_song_only_within_the_open_pack() {
        let mut place = MenuPlace::default();
        let mut selection = crate::screens::select::SelectPlace {
            open: Some(pack_key(Some("Pack"))),
            song: Some("u-song".into()),
            chart: Some(3),
            ..Default::default()
        };
        place.remember(&selection);
        selection.song = None;
        place.remember(&selection);
        assert_eq!(place.song.as_deref(), Some("u-song"));
        selection.open = Some(pack_key(Some("Other")));
        place.remember(&selection);
        assert!(place.song.is_none());
        assert!(place.chart.is_none());
    }

    #[test]
    fn places_keep_their_stored_shape() {
        storage::install(Rc::new(storage::MemoryStore::default()));
        assert_eq!(MenuPlace::load(), MenuPlace::default());
        // As the web stored it, a field missing.
        storage::set(
            Area::Session,
            KEY,
            r#"{"known":true,"open":"pack:ddr","chart":["u-1",2],"scroll":120.5,"search":"sak"}"#,
        )
        .unwrap();
        let p = MenuPlace::load();
        assert_eq!(p.open.as_deref(), Some("pack:ddr"));
        assert_eq!(p.chart, Some(("u-1".into(), 2)));
        assert_eq!(p.searched, "");
        p.save();
        assert_eq!(MenuPlace::load(), p);
        assert_eq!(pack_key(Some("DDR")), "pack:ddr");
        assert_eq!(pack_key(None), "bundled");
        // The favorites' pack: a key no pack has.
        assert_eq!(pack_key(Some(FAVORITES_PACK)), FAVORITES_KEY);
        assert_ne!(pack_key(Some("Favorites")), FAVORITES_KEY);
        assert!(is_favorites(Some(FAVORITES_PACK)) && !is_favorites(Some("Favorites")));
    }
}
