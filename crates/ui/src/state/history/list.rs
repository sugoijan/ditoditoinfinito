//! The play history screen's list (round HS, `docs/plans/play-history.md`,
//! "The history screen"): every kept play across every song, newest
//! first, a heading for each local day; each row's facts as values the
//! screen words ([`Row`]), built only for the rows shown ([`PlayList::row`]).
//!
//! Made from the summaries ([`History`]), the library's songs as song
//! select knows them ([`KnownSong`], `crate::state::select_view::history_songs`)
//! and the player's settings (the Score display, the rules each chart is
//! played by now). Pure: the shells hand it what they have.
//!
//! A play whose song is gone shows only what is still known (where its
//! song came from, when a source found it: [`super::PlayOrigin`]), never
//! an invented title, and only the actions it still has ([`Actions`]).
//! The filters ([`Filters`]) are plain values the screen keeps for the
//! session, never in the stored settings.

use std::cell::OnceCell;
use std::collections::HashMap;
use std::rc::Rc;

use ddi_chart::ChartDigest;
use ddi_engine::rules::RulesetKey;

use super::{BestKey, Ending, History, PlayOrigin, Worked, list_grade, list_lamp, score_text_as};
use crate::screens::data::{ChartEntry, Difficulty, SongEntry};

/// A song of the library as the list names it: song select's entry
/// (every chart, generated versions too, whatever the options show) and
/// the rules each of its charts is played by now, as a best's key
/// ([`RulesetKey::best_key`]), `rulesets[i]` for `entry.charts[i]`.
#[derive(Clone, Debug, PartialEq)]
pub struct KnownSong {
    pub entry: SongEntry,
    pub rulesets: Vec<RulesetKey>,
}

/// What the list shows: the search (folded as song select folds it, over
/// a song's title and artist) and three switches.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Filters {
    pub search: String,
    /// Only plays judged under the rules their chart is played by now.
    pub this_ruleset: bool,
    /// Only a chart's best play under each ruleset.
    pub bests: bool,
    /// No quit and no autoplayed play.
    pub hide_quits: bool,
}

impl Filters {
    /// Whether anything is filtered out.
    pub fn any(&self) -> bool {
        !self.search.trim().is_empty() || self.this_ruleset || self.bests || self.hide_quits
    }
}

/// A line of the list: a day's heading (days since the Unix epoch in the
/// player's time) or a play (its place in [`PlayList`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Day(i64),
    Play(usize),
}

/// What can be done from a row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Actions {
    /// Its results, and its replay: the chart is in the library.
    pub results: bool,
    pub watch: bool,
    /// Its results from its summary alone (round DW): its song is gone or
    /// its chart changed since, and the play was worked out.
    pub summary: bool,
    /// Song select on its song and chart.
    pub go_to_song: bool,
    /// Its song fetched again from where it was found (desktop's song
    /// sources; the shell says whether that source is on).
    pub play: bool,
    /// Forgotten (always).
    pub remove: bool,
}

/// Where a song that is not in the library came from, and whether its
/// source can be asked for it now (the shell's to say: desktop's song
/// sources; the web has none).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    /// Its source is on: Play fetches it again.
    Ready,
    /// Its source is installed but off (This computer switched off).
    SourceOff,
    /// Its plugin is not installed any more.
    NotInstalled,
}

/// A row's chart, as song select names it.
#[derive(Clone, Debug, PartialEq)]
pub struct RowChart {
    /// Its style's id (named by `crate::screens::data::style_name`: every
    /// style the library lists has a message, so no layout name of the
    /// song's own is kept; an id none names is shown as it is, data).
    pub style: String,
    pub difficulty: Difficulty,
    pub meter: u32,
    /// Song select's entry, where the library has the chart: its name,
    /// its meter as shown, its version's mark.
    pub entry: Option<ChartEntry>,
}

/// A row's facts, as values.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub id: String,
    /// When, in the player's time ("14:03"; the day is its heading's).
    pub time: String,
    /// The song's title and artist: the library's, else where it was
    /// found's ([`Row::origin`]); `None` when nothing knows them.
    pub title: Option<String>,
    pub artist: Option<String>,
    /// Its banner, a texture source (the library's song alone).
    pub banner: Option<String>,
    /// Its chart, where the library or its origin names it.
    pub chart: Option<RowChart>,
    /// As the player's Score display shows it ("96.77%", "7,012,345"),
    /// "…" while it waits to be worked out.
    pub score: String,
    /// As the lists write it ("AD", "S", "QUIT").
    pub grade: String,
    /// The lamp's name and short text (`super::Lamp::names`); the text
    /// empty where it would say the grade again (a quit's QUIT).
    pub lamp: &'static str,
    pub lamp_text: &'static str,
    /// The rules it was judged by, only where they are not those its
    /// chart is played by now.
    pub ruleset: Option<String>,
    pub autoplay: bool,
    pub quit: bool,
    /// Judged again under rules other than those it was played by.
    pub rejudged: bool,
    /// Its chart's best under its rules.
    pub best: bool,
    /// Waits to be worked out again.
    pub pending: bool,
    /// Where its song came from, when it is not in the library: the
    /// source's id and whether it can be asked now.
    pub origin: Option<(PlayOrigin, Option<Found>)>,
    /// Song select's song and chart for Go to the song (a play whose
    /// chart changed since: the song's chart at its place then, else its
    /// first), and that chart's style.
    pub song: Option<(String, usize)>,
    pub style: Option<String>,
    /// Its song is in the library, its chart is not any more (changed
    /// since: saved in the chart editor, its pack updated in place): the
    /// song named, the chart unknown, no results and no replay.
    pub changed: bool,
    /// The song's pack, as song select groups it (`None`: the bundled
    /// songs): where Go to the song opens the list.
    pub pack: Option<String>,
    pub actions: Actions,
}

/// One play, as much as the filters and its row need.
#[derive(Clone, Debug)]
struct Play {
    id: String,
    time: f64,
    day: i64,
    /// Minutes east of UTC at its time.
    zone: i32,
    /// The library's song and chart (indexes in [`PlayList::songs`]); a
    /// song with no chart where its chart changed since.
    song: Option<usize>,
    chart: Option<usize>,
    /// The chart's place in its song as kept (`super::ChartKey::index`).
    index: u32,
    ruleset: RulesetKey,
    worked: Option<Worked>,
    rejudged: bool,
    autoplay: bool,
    quit: bool,
    pending: bool,
    best: bool,
    /// Judged under the rules its chart is played by now.
    current: bool,
    origin: Option<PlayOrigin>,
}

/// Every kept play, newest first, and the library it is named from.
#[derive(Clone, Debug, Default)]
pub struct PlayList {
    plays: Vec<Play>,
    songs: Rc<SongIndex>,
    percent: bool,
}

/// The library's songs as the list names its plays, found by their ids
/// and their charts' contents: made once for the library and the settings
/// it was named under, whatever plays come and go (round S6B: every
/// change of the plays made it again).
#[derive(Debug, Default)]
pub struct SongIndex {
    songs: Vec<KnownSong>,
    /// A song's place by its id, the first of an id.
    by_id: HashMap<String, usize>,
    /// A chart's song and place by its content, the first of a content.
    by_digest: HashMap<ChartDigest, (usize, usize)>,
    /// Each song's search text, folded at the first search.
    haystacks: OnceCell<Vec<String>>,
}

#[cfg(test)]
thread_local! {
    /// TESTS ONLY: how many indexes were made.
    pub(crate) static INDEXES_MADE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

impl SongIndex {
    pub fn new(songs: Vec<KnownSong>) -> SongIndex {
        #[cfg(test)]
        INDEXES_MADE.set(INDEXES_MADE.get() + 1);
        let mut by_id: HashMap<String, usize> = HashMap::with_capacity(songs.len());
        let mut by_digest: HashMap<ChartDigest, (usize, usize)> = HashMap::new();
        for (s, song) in songs.iter().enumerate() {
            by_id.entry(song.entry.id.clone()).or_insert(s);
            for (c, chart) in song.entry.charts.iter().enumerate() {
                if let Some(d) = chart.digest {
                    by_digest.entry(d).or_insert((s, c));
                }
            }
        }
        SongIndex {
            songs,
            by_id,
            by_digest,
            haystacks: OnceCell::new(),
        }
    }

    /// Each song's search text, `fold` folding it as the screens' search
    /// does: folded at the first asking.
    fn haystacks(&self, fold: &dyn Fn(&str) -> String) -> &[String] {
        self.haystacks.get_or_init(|| {
            let f = |s: &str| fold(s);
            self.songs
                .iter()
                .map(|s| {
                    let e = &s.entry;
                    ddi_library::search::haystack(
                        [e.title.as_str(), e.artist.as_str()],
                        [e.title_translit.as_str(), e.artist_translit.as_str()],
                        &f,
                    )
                })
                .collect()
        })
    }
}

/// A play's day and time in the player's time, `tz_minutes` east of UTC.
fn local_minutes(ms: f64, tz_minutes: i32) -> i64 {
    (ms / 60_000.0).floor() as i64 + i64::from(tz_minutes)
}

/// How many plays follow the day's heading at `at` in `items`.
pub fn day_count(items: &[Item], at: usize) -> usize {
    items
        .get(at + 1..)
        .unwrap_or_default()
        .iter()
        .take_while(|i| matches!(i, Item::Play(_)))
        .count()
}

/// A day ([`Item::Day`]) as "2026-12-09".
pub fn day_text(day: i64) -> String {
    let (y, m, d) = ddi_library::date::civil_from_days(day);
    format!("{y:04}-{m:02}-{d:02}")
}

/// The day (days since the Unix epoch in the player's time) of `ms`
/// since the epoch, `tz_minutes` east of UTC: a play's, and the screen
/// clock's today.
pub fn local_day(ms: f64, tz_minutes: i32) -> i64 {
    local_minutes(ms, tz_minutes).div_euclid(1440)
}

/// A day's heading as the screen words it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DayName {
    Today,
    Yesterday,
    /// Any other day, a day after today too (a play kept while the clock
    /// was set ahead).
    Date {
        year: i64,
        month: u32,
        day: u32,
    },
}

/// How the heading of `day` reads when it is `today` by the screen's
/// clock (`None`: the shell gave no clock, every day its date).
pub fn day_name(day: i64, today: Option<i64>) -> DayName {
    match today.map(|t| t - day) {
        Some(0) => DayName::Today,
        Some(1) => DayName::Yesterday,
        _ => {
            let (year, month, day) = ddi_library::date::civil_from_days(day);
            DayName::Date { year, month, day }
        }
    }
}

impl PlayList {
    /// The list of `history`'s plays, named from `songs`; `default_rules`
    /// the rules a chart the library does not know would be played by
    /// now (the settings' own, as a best's key); `percent` whether a DDI
    /// score shows as its percent; `tz` the minutes east of UTC at a time
    /// (ms since the epoch).
    pub fn new(
        history: &History,
        songs: Vec<KnownSong>,
        default_rules: &RulesetKey,
        percent: bool,
        tz: &dyn Fn(f64) -> i32,
    ) -> PlayList {
        PlayList::named(history, Rc::new(SongIndex::new(songs)), default_rules, percent, tz)
    }

    /// [`PlayList::new`] over songs already indexed (kept while only the
    /// plays change).
    pub fn named(
        history: &History,
        index: Rc<SongIndex>,
        default_rules: &RulesetKey,
        percent: bool,
        tz: &dyn Fn(f64) -> i32,
    ) -> PlayList {
        let SongIndex {
            songs,
            by_id,
            by_digest,
            ..
        } = &*index;
        let bests = history.bests();
        // The time zone's offset asked at both ends of an hour of plays,
        // not for each play: the same at both, every play of that hour
        // has it; where they differ (a change within that hour, which
        // falls on a half hour in some places), each play is asked.
        let mut zones: HashMap<i64, Option<i32>> = HashMap::new();
        let mut plays = Vec::with_capacity(history.len());
        for (id, s) in history.iter().collect::<Vec<_>>().into_iter().rev() {
            // Where the record says, else any song with a chart of its
            // content (a pack imported again has new ids).
            let by_song = by_id.get(s.chart.song.as_str()).copied();
            let at = by_song
                .and_then(|i| {
                    let c = songs[i]
                        .entry
                        .charts
                        .iter()
                        .position(|c| c.digest == Some(s.chart.digest))?;
                    Some((i, c))
                })
                .or_else(|| by_digest.get(&s.chart.digest).copied());
            // Its song is still here, its chart's content is nowhere (a
            // chart changed since): the song named, the chart unknown.
            let changed = if at.is_none() { by_song } else { None };
            let now = at.map_or(default_rules, |(i, c)| &songs[i].rulesets[c]);
            let (ruleset, worked, rejudged) = s.view(Some(now));
            let best = s.counts()
                && worked.is_some_and(|w| {
                    bests
                        .get(&BestKey {
                            digest: s.chart.digest,
                            ruleset: ruleset.best_key(),
                            assist: w.assist,
                        })
                        .is_some_and(|b| b.score_play == *id)
                });
            let hour = (s.time / 3_600_000.0).floor();
            let zone = zones
                .entry(hour as i64)
                .or_insert_with(|| {
                    let start = hour * 3_600_000.0;
                    let first = tz(start);
                    (first == tz(start + 3_599_999.0)).then_some(first)
                })
                .unwrap_or_else(|| tz(s.time));
            plays.push(Play {
                id: id.clone(),
                time: s.time,
                day: local_day(s.time, zone),
                zone,
                song: at.map(|(i, _)| i).or(changed),
                chart: at.map(|(_, c)| c),
                index: s.chart.index,
                current: ruleset.best_key() == *now,
                ruleset: ruleset.clone(),
                worked: worked.cloned(),
                rejudged,
                autoplay: s.autoplay,
                quit: s.ended == Ending::Quit,
                pending: s.is_stale(),
                best,
                origin: (at.is_none() && changed.is_none())
                    .then(|| s.origin.clone())
                    .flatten(),
            });
        }
        // A heading a day: where the local day goes back as the time
        // goes on (a change of offset past midnight), its plays join
        // that day's, the newest first within each day.
        if !plays.is_sorted_by(|a, b| a.day >= b.day) {
            plays.sort_by_key(|p| std::cmp::Reverse(p.day));
        }
        PlayList {
            plays,
            songs: index,
            percent,
        }
    }

    /// How many plays are kept.
    pub fn len(&self) -> usize {
        self.plays.len()
    }

    pub fn is_empty(&self) -> bool {
        self.plays.is_empty()
    }

    /// The play at `i`'s id.
    pub fn id(&self, i: usize) -> Option<&str> {
        self.plays.get(i).map(|p| p.id.as_str())
    }

    /// Forgets the play `id` (removed by the player: the list goes on
    /// without it until the history is read again); whether it was here.
    pub fn remove(&mut self, id: &str) -> bool {
        let Some(i) = self.position(id) else {
            return false;
        };
        self.plays.remove(i);
        true
    }

    /// The place of the play `id`, if kept.
    pub fn position(&self, id: &str) -> Option<usize> {
        self.plays.iter().position(|p| p.id == id)
    }

    /// The lines `filters` leave, newest first, a day's heading before
    /// its first play; `fold` folds text as the screens' search does.
    pub fn items(&mut self, filters: &Filters, fold: &dyn Fn(&str) -> String) -> Vec<Item> {
        let query = (!filters.search.trim().is_empty())
            .then(|| ddi_library::search::Query::new(&filters.search, &|s: &str| fold(s)));
        let haystacks = query.is_some().then(|| self.songs.haystacks(fold));
        let mut out = Vec::new();
        let mut day = None;
        for (i, p) in self.plays.iter().enumerate() {
            if filters.this_ruleset && !p.current
                || filters.bests && !p.best
                || filters.hide_quits && (p.quit || p.autoplay)
            {
                continue;
            }
            if let Some(q) = &query {
                let found = match (p.song, &p.origin, haystacks) {
                    (Some(s), _, Some(h)) => q.matches(&h[s]),
                    (None, Some(o), _) => {
                        let f = |s: &str| fold(s);
                        q.matches(&ddi_library::search::haystack(
                            [o.title.as_str(), o.artist.as_str()],
                            [],
                            &f,
                        ))
                    }
                    _ => false,
                };
                if !found {
                    continue;
                }
            }
            if day != Some(p.day) {
                day = Some(p.day);
                out.push(Item::Day(p.day));
            }
            out.push(Item::Play(i));
        }
        out
    }

    /// The row of the play at `i`, `found` saying whether a song's source
    /// can be asked for it now (`None`: the shell has no sources).
    pub fn row(&self, i: usize, found: &dyn Fn(&PlayOrigin) -> Option<Found>) -> Option<Row> {
        let p = self.plays.get(i)?;
        let song = p.song.map(|s| &self.songs.songs[s]);
        let chart = song.zip(p.chart).map(|(s, c)| &s.entry.charts[c]);
        let origin = p.origin.as_ref();
        let (lamp, lamp_text) = match &p.worked {
            Some(w) => w.lamp.names(),
            None => ("None", ""),
        };
        let grade = p
            .worked
            .as_ref()
            .map_or(String::new(), |w| list_grade(&w.grade).to_string());
        // A lamp that says what the grade says (a quit's QUIT) is said
        // once, in the grade's place.
        let lamp_text = list_lamp(&grade, lamp_text);
        let minutes = local_minutes(p.time, p.zone).rem_euclid(1440);
        let found = origin.and_then(found);
        let known = chart.is_some();
        // Go to the song's chart: the play's, else (its chart changed
        // since) the song's chart at its place then, else its first.
        let go_to = song.and_then(|s| {
            chart.or_else(|| {
                let charts = &s.entry.charts;
                charts
                    .iter()
                    .find(|c| c.index == p.index as usize)
                    .or_else(|| charts.first())
            })
        });
        Some(Row {
            id: p.id.clone(),
            time: format!("{:02}:{:02}", minutes / 60, minutes % 60),
            title: song
                .map(|s| s.entry.title.clone())
                .or_else(|| origin.map(|o| o.title.clone())),
            artist: song
                .map(|s| s.entry.artist.clone())
                .or_else(|| origin.map(|o| o.artist.clone())),
            banner: song.and_then(|s| s.entry.banner.clone()),
            chart: match (chart, origin) {
                (Some(c), _) => Some(RowChart {
                    style: c.style.clone(),
                    difficulty: c.difficulty,
                    meter: c.meter,
                    entry: Some(c.clone()),
                }),
                (None, Some(o)) => Some(RowChart {
                    style: o.chart.style.clone(),
                    difficulty: o.chart.difficulty,
                    meter: o.chart.meter,
                    entry: None,
                }),
                (None, None) => None,
            },
            score: p
                .worked
                .as_ref()
                .map_or("…".into(), |w| score_text_as(&w.score, self.percent)),
            grade,
            lamp,
            lamp_text,
            ruleset: (!p.current).then(|| super::replay::ruleset_name(&p.ruleset)),
            autoplay: p.autoplay,
            quit: p.quit,
            rejudged: p.rejudged,
            best: p.best,
            pending: p.pending,
            song: song.zip(go_to).map(|(s, c)| (s.entry.id.clone(), c.index)),
            style: go_to.map(|c| c.style.clone()),
            changed: song.is_some() && chart.is_none(),
            pack: song.and_then(|s| s.entry.pack.clone()),
            actions: Actions {
                results: known,
                watch: known,
                summary: !known && p.worked.is_some(),
                go_to_song: go_to.is_some(),
                play: !known && found == Some(Found::Ready),
                remove: true,
            },
            origin: origin.map(|o| (o.clone(), found)),
        })
    }
}

/// A kept play whose song is gone or whose chart changed since, as its
/// summary-only results show it (round DW): what its summary kept, and
/// why only that shows. Nothing judged again.
#[derive(Clone, Debug, PartialEq)]
pub struct SummaryShown {
    pub worked: Worked,
    /// The rules it was judged by last.
    pub ruleset: RulesetKey,
    pub autoplay: bool,
    pub quit: bool,
    /// When it was played, in the player's time ("2026-12-09 14:50").
    pub when: String,
    pub why: SummaryWhy,
}

/// Why a play's results show its summary alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SummaryWhy {
    /// Its song is not in the library.
    Gone,
    /// Its song is, its chart changed since.
    ChartChanged,
}

impl PlayList {
    /// The summary-only results of the play at `i` ([`SummaryShown`]),
    /// where its chart is not in the library and it was worked out.
    pub fn summary(&self, i: usize) -> Option<SummaryShown> {
        let p = self.plays.get(i)?;
        if p.chart.is_some() {
            return None;
        }
        Some(SummaryShown {
            worked: p.worked.clone()?,
            ruleset: p.ruleset.clone(),
            autoplay: p.autoplay,
            quit: p.quit,
            when: super::replay::local_time(p.time, p.zone),
            why: if p.song.is_some() {
                SummaryWhy::ChartChanged
            } else {
                SummaryWhy::Gone
            },
        })
    }
}

#[cfg(test)]
#[path = "list_tests.rs"]
mod tests;
