//! Song select's data from a library, the settings and the play history
//! (`crate::screens::data::SelectData`), for any shell: every song in
//! every style, packs in list order (the bundled songs first), each chart
//! with the player's best under the rules the settings choose for it.
//! Both shells build their list with it (plan `desktop`, 7.3
//! and 7.1): desktop's `songs.rs`, the web's `select_data.rs`.

use std::collections::HashMap;

use ddi_chart::simplify::Derivation;
use ddi_chart::{Difficulty, Layout};
use ddi_library::manifest::{ChartInfo, ManifestEntry};

use ddi_engine::rules::RulesetKey;

use super::history::model::{Made, PlayerModel, Scales};
use super::history::{Best as HistoryBest, BestKey, ChartDigest, History, Played, score_text_as};
use super::place::MenuPlace;
use super::settings::{CenterVersions, Settings};
use crate::screens::data::{
    Best, ChartEntry, ImportView, PackEntry, SelectData, SongEntry, StyleDef,
};

/// A pack's name as the screens show it: the bundled songs' (`None`), the
/// favorites' ([`super::place::FAVORITES_PACK`]) and desktop's fetched
/// songs' ([`super::place::FETCHED_PACK`]) by their messages
/// (`select-pack-bundled`, `select-pack-favorites`,
/// `sources-pack-fetched`), any other as data
/// (the name its folder or its files give it).
pub fn pack_label(name: Option<&str>) -> ddi_l10n::UiText {
    match name {
        None => ddi_l10n::msg::select::pack_bundled(),
        Some(super::place::FAVORITES_PACK) => ddi_l10n::msg::select::pack_favorites(),
        // Desktop's alone (its message's area is not the web's).
        #[cfg(not(target_arch = "wasm32"))]
        Some(super::place::FETCHED_PACK) => ddi_l10n::msg::sources::pack_fetched(),
        Some(name) => ddi_l10n::UiText::data(name),
    }
}

/// A song of the library as the list shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Listed<'a> {
    pub entry: &'a ManifestEntry,
    /// Its pack; `None` for a bundled song, and on the entries a play's
    /// prompt and results are given, which show no pack.
    pub pack: Option<String>,
    /// The pack's own cover, separately from the song banner.
    pub pack_banner: Option<String>,
    /// Its banner, background, jacket and CD title as texture sources.
    pub banner: Option<String>,
    pub background: Option<String>,
    pub jacket: Option<String>,
    pub cd_title: Option<String>,
    /// It can be removed from the list.
    pub removable: bool,
}

impl<'a> Listed<'a> {
    /// A bundled song as the list shows it: its banner and background
    /// under `songs/<id>/`.
    pub fn bundled(e: &'a ManifestEntry) -> Listed<'a> {
        let at = |file: &Option<ddi_library::path::RelPathBuf>| {
            file.as_ref().map(|b| format!("songs/{}/{b}", e.id))
        };
        Listed {
            entry: e,
            pack: None,
            pack_banner: None,
            banner: at(&e.banner),
            background: at(&e.background),
            jacket: at(&e.jacket),
            cd_title: at(&e.cd_title),
            removable: false,
        }
    }
}

/// Layouts with charts in `songs`: the built-in ones in their order,
/// then the ones songs define themselves, by name.
pub fn library_styles<'a>(songs: impl Iterator<Item = &'a ManifestEntry> + Clone) -> Vec<Layout> {
    library_styles_where(songs, |_, _| true)
}

/// [`library_styles`] of the charts `keep` keeps (of their songs).
fn library_styles_where<'a>(
    songs: impl Iterator<Item = &'a ManifestEntry> + Clone,
    keep: impl Fn(&ManifestEntry, &ChartInfo) -> bool,
) -> Vec<Layout> {
    let keep = &keep;
    let mut ids: Vec<&str> = songs
        .clone()
        .flat_map(|e| {
            e.charts
                .iter()
                .filter(move |c| keep(e, c))
                .map(|c| c.layout.as_str())
        })
        .collect();
    ids.sort_unstable();
    ids.dedup();
    let mut layouts: Vec<Layout> = ids
        .into_iter()
        .filter_map(|id| {
            Layout::builtin(id).or_else(|| {
                songs
                    .clone()
                    .find_map(|e| e.layouts.iter().find(|l| l.id == id).cloned())
            })
        })
        .collect();
    let order = Layout::builtin_ids();
    layouts.sort_by(|a, b| {
        let rank = |l: &Layout| order.iter().position(|b| *b == l.id).unwrap_or(order.len());
        rank(a)
            .cmp(&rank(b))
            .then(a.name.cmp(&b.name))
            .then(a.id.cmp(&b.id))
    });
    layouts
}

fn difficulty(name: &str) -> Difficulty {
    Difficulty::from_name(name).unwrap_or(Difficulty::Edit)
}

/// Whether the song list shows `c`, a chart of `song`: an additional
/// version or a conversion only with its option on, and a version without centers, by
/// default, only where its style has no original of its difficulty (an
/// Edit, each its own chart, always). Generation is independent of the
/// setting, so indexes stay stable.
fn shows(song: &ManifestEntry, c: &ChartInfo, settings: &Settings) -> bool {
    use ddi_chart::simplify::Derivation;
    match c.derivation {
        None => true,
        Some(Derivation::WithoutOnigiri { .. }) => settings.simplify_onigiri,
        Some(Derivation::FromPumpSingle { .. }) => settings.convert_pump_single,
        Some(Derivation::FromFiveKeys { .. }) => settings.convert_five_keys,
        Some(Derivation::WithoutCenter { .. }) => match settings.simplify_center {
            CenterVersions::Off => false,
            CenterVersions::All => true,
            CenterVersions::Missing => {
                let d = difficulty(&c.difficulty);
                d == Difficulty::Edit
                    || !song.charts.iter().any(|o| {
                        o.derivation.is_none()
                            && o.layout == c.layout
                            && difficulty(&o.difficulty) == d
                    })
            }
        },
    }
}

/// The best keys worked out so far in one [`select_data`], by what
/// [`Settings::best_key_for`] reads of a chart.
type BestKeys<'a> = HashMap<(&'a str, bool, bool, bool, Option<bool>), RulesetKey>;

/// The player's best on a chart under the rules the settings choose for
/// it. Original charts show unassisted bests; generated charts show their
/// own assisted bests. Autoplay never counts.
fn best_of<'a>(
    entry: &ManifestEntry,
    chart: &'a ChartInfo,
    settings: &Settings,
    bests: &HashMap<BestKey, HistoryBest>,
    keys: &mut BestKeys<'a>,
) -> Option<Best> {
    let digest = chart.digest?;
    let key = BestKey {
        digest,
        ruleset: rules_for(entry, chart, settings, keys),
        assist: chart.derivation.as_ref().is_some_and(Derivation::assisted),
    };
    let b = bests.get(&key)?;
    let (lamp, lamp_text) = b.lamp.names();
    Some(Best {
        grade: super::history::list_grade(&b.grade).to_string(),
        score: score_text_as(&b.score, settings.ddi_percent()),
        lamp: lamp.into(),
        lamp_text: lamp_text.into(),
        pending: b.pending,
        plays: b.plays,
        play: b.score_play.clone(),
        last_played: b.last_played,
    })
}

/// The rules `entry`'s chart `chart` is played by now, as a best's key
/// ([`Settings::best_key_for`]), worked out once a kind of chart in `keys`.
fn rules_for<'a>(
    entry: &ManifestEntry,
    chart: &'a ChartInfo,
    settings: &Settings,
    keys: &mut BestKeys<'a>,
) -> RulesetKey {
    let danoni = entry.is_danoni_work();
    let ffr = ddi_library::ffr::is_level_chart(&entry.chart);
    // A version made from a pump chart keeps its game's holds.
    let pump = ddi_chart::simplify::pump_game(&chart.layout, chart.derivation.as_ref());
    keys.entry((chart.layout.as_str(), pump, danoni, ffr, chart.excessive))
        .or_insert_with(|| {
            settings.best_key_for(
                &chart.layout,
                chart.derivation.as_ref(),
                danoni,
                ffr,
                chart.excessive,
            )
        })
        .clone()
}

/// The player model and the charts' levels it was made with.
type Player<'m> = Option<(&'m PlayerModel, &'m HashMap<ChartDigest, Scales>)>;

fn song_entry<'a>(
    s: &Listed<'a>,
    pack: Option<&str>,
    settings: &Settings,
    (bests, played, player): (&HashMap<BestKey, HistoryBest>, &Played, Player<'_>),
    keys: &mut BestKeys<'a>,
) -> SongEntry {
    let entry = s.entry;
    SongEntry {
        // Any chart, shown or not (a version the options hide now).
        played: played.song(&entry.id, entry.charts.iter().map(|c| c.digest)),
        room_only: false,
        id: entry.id.clone(),
        title: entry.title.clone(),
        artist: entry.artist.clone(),
        pack: pack.map(str::to_string),
        bpm_text: entry.bpm.replace('-', "–"),
        length: entry.length as f32,
        banner: s.banner.clone(),
        background: s.background.clone(),
        jacket: s.jacket.clone(),
        cd_title: s.cd_title.clone(),
        charts: entry
            .charts
            .iter()
            .filter(|c| shows(entry, c, settings))
            .inspect(|c| remember_rating(c))
            .map(|c| ChartEntry {
                style: c.layout.clone(),
                difficulty: difficulty(&c.difficulty),
                meter: c.meter,
                notes: c.notes as u32,
                credit: c.credit.clone(),
                index: c.index,
                name: chart_name(entry, c).to_string(),
                best: best_of(entry, c, settings, bests, keys),
                digest: c.digest,
                version: c.derivation.as_ref().map(Derivation::kind),
                groove: c.groove,
                facts: player.and_then(|p| facts_of(entry, c, settings, p, keys)),
            })
            .collect(),
        removable: s.removable,
        offset_ms: (settings.song_offset(&entry.id) * 1000.0).round() as i32,
        title_translit: entry.title_translit.clone(),
        artist_translit: entry.artist_translit.clone(),
        credit: entry.credit.clone(),
    }
}

/// What song select reads of `entry`'s chart `chart` from the player
/// model: started as the settings play it (its rules, and assisted where
/// it is a version that is or the settings' transform is, as a play keeps
/// it, `History::best_of_play`).
fn facts_of<'a>(
    entry: &ManifestEntry,
    chart: &'a ChartInfo,
    settings: &Settings,
    (model, scales): (&PlayerModel, &HashMap<ChartDigest, Scales>),
    keys: &mut BestKeys<'a>,
) -> Option<super::history::model::ChartFacts> {
    let digest = chart.digest?;
    let key = BestKey {
        digest,
        ruleset: rules_for(entry, chart, settings, keys),
        assist: chart.derivation.as_ref().is_some_and(Derivation::assisted)
            || settings.transform.is_assist(),
    };
    Some(model.facts(&key, scales.get(&digest).copied().unwrap_or_default()))
}

/// Every chart's levels on the scales at hand, by its content: its meter,
/// its MSD's overall and its DDI estimate's level, the bundled ones' from
/// their manifest, the others' as the ratings keep them where they are
/// made (`crate::state::ratings`).
fn chart_scales(songs: &[Listed<'_>]) -> HashMap<ChartDigest, Scales> {
    let mut out = HashMap::new();
    for c in songs.iter().flat_map(|s| &s.entry.charts) {
        let Some(d) = c.digest else { continue };
        out.entry(d).or_insert_with(|| Scales {
            meter: Some(f64::from(c.meter)),
            msd: c
                .msd
                .or_else(|| crate::state::ratings::get(d))
                .map(|v| f64::from(v[0])),
            estimate: c
                .estimate
                .clone()
                .or_else(|| crate::state::ratings::estimate(d).flatten())
                .map(|e| f64::from(e.decimal)),
        });
    }
    out
}

thread_local! {
    /// The player model [`select_data`] made last, and the history it was
    /// made of (its [`History::stamp`]).
    static MADE: std::cell::RefCell<Option<(u64, std::rc::Rc<Made>)>> =
        const { std::cell::RefCell::new(None) };
}

/// The player model of `history` with the charts' levels `scales`: the
/// one made last where both are what it was made of (it reads nothing
/// else; cleanup 7, efficiency 3), else made now.
fn player_model(history: &History, scales: HashMap<ChartDigest, Scales>) -> std::rc::Rc<Made> {
    MADE.with_borrow_mut(|last| {
        if let Some((stamp, made)) = last.as_ref()
            && *stamp == history.stamp()
            && made.scales == scales
        {
            return made.clone();
        }
        let model = PlayerModel::make(history, &|d| scales.get(&d).copied().unwrap_or_default());
        let made = std::rc::Rc::new(Made { model, scales });
        *last = Some((history.stamp(), made.clone()));
        made
    })
}

/// A bundled chart's MSD from its manifest, known by its digest for the
/// session (`crate::state::ratings`), so every screen finds it as it finds
/// a rated one.
fn remember_rating(c: &ddi_library::manifest::ChartInfo) {
    if let (Some(d), Some(v)) = (c.digest, c.msd) {
        crate::state::ratings::remember(d, v);
    }
    // Its DDI estimate (round Z2), the same way.
    if let (Some(d), Some(e)) = (c.digest, &c.estimate) {
        crate::state::ratings::remember_estimate(d, e.clone());
    }
}

/// What the manifest knows of the charts of `entry`, for a play of it that
/// no listing came before (one opened at its address).
pub fn remember_ratings(entry: &ManifestEntry) {
    entry.charts.iter().for_each(remember_rating);
}

/// The library's songs as the play history screen names its plays
/// (`super::history::list`): each with every chart (a version the options
/// hide too), its pack and banner, and the rules each chart is played by
/// now as a best's key, as song select keeps its bests.
pub fn history_songs(
    songs: &[Listed<'_>],
    settings: &Settings,
) -> Vec<super::history::list::KnownSong> {
    let mut keys = BestKeys::new();
    songs
        .iter()
        .map(|s| {
            let entry = s.entry;
            let rulesets = entry
                .charts
                .iter()
                .map(|c| rules_for(entry, c, settings, &mut keys))
                .collect();
            let mut listed = plain_song_entry(entry);
            listed.pack = s.pack.clone();
            listed.banner = s.banner.clone();
            super::history::list::KnownSong {
                entry: listed,
                rulesets,
            }
        })
        .collect()
}

/// A song's entry as listed with nothing of the player's (no pack, no
/// bests, every chart): an online room's shared song, read from its share
/// (`crate::state::room::picked_of`).
pub fn plain_song_entry(entry: &ManifestEntry) -> SongEntry {
    SongEntry {
        id: entry.id.clone(),
        title: entry.title.clone(),
        artist: entry.artist.clone(),
        bpm_text: entry.bpm.replace('-', "–"),
        length: entry.length as f32,
        charts: entry
            .charts
            .iter()
            .inspect(|c| remember_rating(c))
            .map(|c| ChartEntry {
                style: c.layout.clone(),
                difficulty: difficulty(&c.difficulty),
                meter: c.meter,
                notes: c.notes as u32,
                credit: c.credit.clone(),
                index: c.index,
                name: chart_name(entry, c).to_string(),
                best: None,
                digest: c.digest,
                version: c.derivation.as_ref().map(Derivation::kind),
                groove: c.groove,
                facts: None,
            })
            .collect(),
        title_translit: entry.title_translit.clone(),
        artist_translit: entry.artist_translit.clone(),
        credit: entry.credit.clone(),
        ..SongEntry::default()
    }
}

/// A chart's name: a version's is its source's (metadata kept before
/// versions took their source's name has an English one of its own).
fn chart_name<'a>(entry: &'a ManifestEntry, c: &'a ChartInfo) -> &'a str {
    c.derivation
        .as_ref()
        .and_then(|d| entry.charts.iter().find(|s| s.index == d.source()))
        .map_or(&c.name, |s| &s.name)
}

/// Song select's data now: `songs` in list order (the bundled ones
/// first), `rereadable` saying which packs can be read again. With
/// `player` (the history is loaded, and `songs` are the library's), each
/// chart with what the player model says of it ([`PlayerModel`], made
/// here from the history's summaries as the bests are, after the history
/// is loaded and after each play kept, and kept for a play's outlook,
/// [`super::history::model::kept`]; made again only where the history
/// or a listed chart's levels changed since it was made last,
/// [`player_model`]); without, none (song select then says today's
/// comments).
pub fn select_data(
    songs: &[Listed<'_>],
    rereadable: &dyn Fn(&str) -> bool,
    settings: &Settings,
    history: &History,
    player: bool,
    place: &MenuPlace,
) -> SelectData {
    let styles: Vec<StyleDef> =
        library_styles_where(songs.iter().map(|s| s.entry), |e, c| shows(e, c, settings))
            .into_iter()
            .map(|l| StyleDef {
                id: l.id,
                name: l.name,
            })
            .collect();
    let bests = history.bests();
    let played = history.played();
    let made = player.then(|| player_model(history, chart_scales(songs)));
    // Kept for a play's outlook (its levels, round S5c).
    if let Some(m) = &made {
        super::history::model::keep(m.clone());
    }
    let player = made.as_deref().map(|m| (&m.model, &m.scales));
    let mut keys = BestKeys::new();
    let mut list = Vec::with_capacity(songs.len());
    let mut packs: Vec<PackEntry> = Vec::new();
    // Packs told apart ignoring case, named as first seen: their places
    // in `packs` by their lowercased names.
    let mut pack_at: HashMap<String, usize> = HashMap::new();
    if songs.iter().any(|s| s.pack.is_none()) {
        packs.push(PackEntry {
            name: None,
            banner: None,
            removable: false,
            rereadable: false,
        });
    }
    for s in songs.iter().filter(|s| s.pack.is_none()) {
        list.push(song_entry(
            s,
            None,
            settings,
            (&bests, &played, player),
            &mut keys,
        ));
    }
    for s in songs.iter() {
        let Some(pack) = &s.pack else { continue };
        let at = *pack_at.entry(pack.to_lowercase()).or_insert_with(|| {
            packs.push(PackEntry {
                name: Some(pack.clone()),
                banner: s.pack_banner.clone(),
                removable: s.removable,
                rereadable: rereadable(pack),
            });
            packs.len() - 1
        });
        let name = packs[at].name.clone();
        list.push(song_entry(
            s,
            name.as_deref(),
            settings,
            (&bests, &played, player),
            &mut keys,
        ));
    }
    let mods = crate::screens::play::mods_summary(
        &settings.transform,
        settings.appearance,
        settings.scroll_action,
        settings.lane_cover,
        None,
    );
    // The StepMania presets' fail type and levels, where they play.
    let rules = if settings.ruleset_mode != ddi_engine::rules::presets::RulesetMode::AllDanoni {
        crate::screens::play::rules_summary(&settings.stepmania)
    } else {
        Vec::new()
    };
    // The first visit: the bundled songs open (else the first pack).
    let is_closed = |name: &Option<String>| place.is_closed(name.as_deref());
    let open = if place.closed.is_none() {
        packs.first()
    } else {
        // Migrate older lists with several expanded packs, favoring the selected song.
        place
            .song
            .as_ref()
            .and_then(|id| list.iter().find(|s| &s.id == id))
            .and_then(|song| {
                packs
                    .iter()
                    .find(|p| p.name == song.pack && !is_closed(&p.name))
            })
            .or_else(|| packs.iter().find(|p| !is_closed(&p.name)))
    };
    let closed = packs
        .iter()
        .filter(|p| open.is_none_or(|o| o.name != p.name))
        .map(|p| p.name.clone())
        .collect();
    SelectData {
        styles,
        songs: list,
        mods,
        rules,
        preferred: place.difficulty.as_deref().and_then(Difficulty::from_name),
        packs,
        closed,
        resume: place.song.clone().map(|song| {
            let chart = place
                .chart
                .as_ref()
                .filter(|(id, _)| *id == song)
                .map(|(_, c)| *c);
            (song, chart)
        }),
        resume_pack: place.open.clone(),
        loading: false,
        style: place.style.clone().or_else(|| Some(settings.style.clone())),
        search: place.search.clone(),
        notices: Vec::new(),
        import: ImportView::default(),
        autoplay: false,
        shared: None,
        favorites: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ddi_chart::simplify::Kind;

    #[test]
    fn onigiri_versions_are_optional_but_the_originals_are_always_listed_and_unassisted() {
        use ddi_chart::formats::danoni::{self, Dos, DosFlags};
        use ddi_engine::player::Player;
        let mut song = danoni::import(&Dos::parse(
            "|musicTitle=Test,Artist|musicUrl=test.ogg|blankFrame=0|difData=5,Hard,3.5|left_data=60|space_data=90|right_data=120|",
            DosFlags::default(),
        )).unwrap().songs.remove(0);
        song.add_chart_versions();
        let mut entry = ddi_library::manifest::summarize(
            ddi_library::manifest::EntryMeta {
                id: "test".into(),
                chart: format!("test.{}", ddi_library::danoni::STORED_EXT).into(),
                ..Default::default()
            },
            &song,
        );
        ddi_library::works::fill_chart_keys(&mut entry, &song);
        let songs = [Listed {
            entry: &entry,
            pack: Some("Test".into()),
            pack_banner: None,
            banner: None,
            background: None,
            jacket: None,
            cd_title: None,
            removable: true,
        }];
        let mut settings = Settings::default();
        let data = select_data(
            &songs,
            &|_| false,
            &settings,
            &History::default(),
            false,
            &MenuPlace::default(),
        );
        // The original, and (by default) its conversion to pump single.
        assert_eq!(data.songs[0].charts.len(), 2);
        assert_eq!(data.songs[0].charts[0].style, "danoni-5");
        assert_eq!(data.songs[0].charts[1].style, "pump-single");
        settings.simplify_onigiri = true;
        let data = select_data(
            &songs,
            &|_| false,
            &settings,
            &History::default(),
            false,
            &MenuPlace::default(),
        );
        assert_eq!(data.songs[0].charts.len(), 3);
        assert!(data.styles.iter().any(|s| s.id == "dance-single"));
        assert!(data.styles.iter().any(|s| s.id == "danoni-5"));
        assert_eq!(
            data.songs[0]
                .charts
                .iter()
                .find(|c| c.style == "danoni-5")
                .unwrap()
                .index,
            0
        );
        for (index, assisted, count) in [(0, false, 3), (1, true, 2)] {
            let player = Player::new(
                &song,
                index,
                settings.ruleset_for(&song.charts[index]),
                settings.play_options(None),
            );
            assert_eq!(player.results().assist, assisted);
            assert_eq!(player.judge().notes().len(), count);
        }
        // Turning the display option back off does not remove a replay's chart.
        settings.simplify_onigiri = false;
        assert!(
            Player::new(
                &song,
                1,
                settings.ruleset_for(&song.charts[1]),
                settings.play_options(None)
            )
            .results()
            .assist
        );
    }

    #[test]
    fn center_free_versions_show_by_default_and_keep_their_holds_ticked() {
        use ddi_engine::player::Player;
        let text = "#TITLE:Pump;#OFFSET:0;#BPMS:0=120;\n\
            #NOTES:\n pump-single:\n:\n Hard:\n 9:\n 0,0,0,0,0:\n\
            10100\n00010\n02000\n03001\n;\n";
        let song = ddi_library::scan::parse_simfile(text, "sm").unwrap();
        // Without center, and on 5 keys.
        assert_eq!(song.charts.len(), 3);
        let mut entry = ddi_library::manifest::summarize(
            ddi_library::manifest::EntryMeta {
                id: "pump".into(),
                chart: "pump.sm".into(),
                ..Default::default()
            },
            &song,
        );
        entry.length = 90.0;
        let songs = [Listed {
            entry: &entry,
            pack: Some("Test".into()),
            pack_banner: None,
            banner: None,
            background: None,
            jacket: None,
            cd_title: None,
            removable: true,
        }];
        // A StepMania preset: pump's holds are ticked under it.
        let mut settings = Settings {
            ruleset: "itg".into(),
            ..Settings::default()
        };
        let styles = |settings: &Settings| {
            let data = select_data(
                &songs,
                &|_| false,
                settings,
                &History::default(),
                false,
                &MenuPlace::default(),
            );
            let mut charts: Vec<_> = data.songs[0]
                .charts
                .iter()
                .map(|c| (c.style.clone(), c.index))
                .collect();
            charts.sort();
            charts
        };
        assert_eq!(
            styles(&settings),
            [
                ("dance-single".to_string(), 1),
                ("danoni-5".to_string(), 2),
                ("pump-single".to_string(), 0)
            ]
        );
        for (index, assisted, notes) in [(0, false, 5), (1, true, 4)] {
            let rules = settings.ruleset_for(&song.charts[index]);
            assert!(rules.judge.hold.is_ticked(), "{index}");
            let player = Player::new(&song, index, rules, settings.play_options(None));
            assert_eq!(player.results().assist, assisted);
            assert_eq!(player.judge().notes().len(), notes);
        }
        settings.simplify_center = CenterVersions::Off;
        assert_eq!(
            styles(&settings),
            [("danoni-5".to_string(), 2), ("pump-single".to_string(), 0)]
        );
    }

    #[test]
    fn center_free_versions_fill_the_missing_difficulties_unless_all_are_asked_for() {
        let text = "#TITLE:Both;#OFFSET:0;#BPMS:0=120;\n\
            #NOTES:\n dance-single:\n:\n Medium:\n 5:\n 0,0,0,0,0:\n1000\n0100\n;\n\
            #NOTES:\n pump-single:\n:\n Medium:\n 6:\n 0,0,0,0,0:\n10000\n00010\n;\n\
            #NOTES:\n pump-single:\n:\n Hard:\n 9:\n 0,0,0,0,0:\n10100\n00010\n;\n\
            #NOTES:\n dance-single:\n Mine:\n Edit:\n 7:\n 0,0,0,0,0:\n0010\n0001\n;\n\
            #NOTES:\n pump-single:\n Theirs:\n Edit:\n 8:\n 0,0,0,0,0:\n00001\n01000\n;\n";
        let song = ddi_library::scan::parse_simfile(text, "sm").unwrap();
        let entry = ddi_library::manifest::summarize(
            ddi_library::manifest::EntryMeta {
                id: "both".into(),
                chart: "both.sm".into(),
                ..Default::default()
            },
            &song,
        );
        let songs = [Listed::bundled(&entry)];
        let single = |versions| {
            let settings = Settings {
                simplify_center: versions,
                ..Settings::default()
            };
            let data = select_data(
                &songs,
                &|_| false,
                &settings,
                &History::default(),
                false,
                &MenuPlace::default(),
            );
            data.songs[0]
                .charts_in("dance-single")
                .iter()
                .map(|c| (c.difficulty.name(), c.meter, c.version))
                .collect::<Vec<_>>()
        };
        let center = Some(Kind::WithoutCenter);
        // The original Medium stands for its difficulty; the Hard and the
        // Edit are new.
        assert_eq!(
            single(CenterVersions::Missing),
            [
                ("Medium", 5, None),
                ("Hard", 9, center),
                ("Edit", 7, None),
                ("Edit", 8, center)
            ]
        );
        assert_eq!(
            single(CenterVersions::All),
            [
                ("Medium", 5, None),
                ("Medium", 6, center),
                ("Hard", 9, center),
                ("Edit", 7, None),
                ("Edit", 8, center)
            ]
        );
        assert_eq!(
            single(CenterVersions::Off),
            [("Medium", 5, None), ("Edit", 7, None)]
        );
    }

    #[test]
    fn conversions_are_listed_with_their_options_and_marked_unassisted() {
        let text = "#TITLE:Pump;#OFFSET:0;#BPMS:0=120;\n\
            #NOTES:\n pump-single:\n:\n Hard:\n 9:\n 0,0,0,0,0:\n10100\n00010\n;\n";
        let song = ddi_library::scan::parse_simfile(text, "sm").unwrap();
        let entry = ddi_library::manifest::summarize(
            ddi_library::manifest::EntryMeta {
                id: "pump".into(),
                chart: "pump.sm".into(),
                ..Default::default()
            },
            &song,
        );
        let songs = [Listed::bundled(&entry)];
        let keys = |settings: &Settings| {
            let data = select_data(
                &songs,
                &|_| false,
                settings,
                &History::default(),
                false,
                &MenuPlace::default(),
            );
            data.songs[0]
                .charts_in("danoni-5")
                .iter()
                .map(|c| (c.index, c.version, c.assisted()))
                .collect::<Vec<_>>()
        };
        let mut settings = Settings::default();
        assert!(settings.convert_pump_single && settings.convert_five_keys);
        assert_eq!(keys(&settings), [(2, Some(Kind::FromPumpSingle), false)]);
        settings.convert_pump_single = false;
        assert_eq!(keys(&settings), []);
    }

    fn entry(id: &str, layout: &str) -> ManifestEntry {
        let mut e: ManifestEntry = serde_json::from_str(&format!(
            r#"{{"id":"{id}","title":"T {id}","artist":"A","chart":"c.sm","music":"m.ogg","bpm":"120-150",
                "charts":[{{"index":0,"layout":"{layout}","difficulty":"Hard","meter":9}}]}}"#
        ))
        .unwrap();
        e.length = 90.0;
        e
    }

    #[test]
    fn only_the_bundled_songs_pack_is_worded_by_its_message() {
        assert!(ddi_l10n::set_language("qps-ploc"));
        assert!(pack_label(None).starts_with('«'));
        // A pack of the message's English name is data.
        assert!(pack_label(Some("Bundled songs")).starts_with('‹'));
        ddi_l10n::set_language("en");
    }

    #[test]
    fn a_version_goes_by_its_source_s_name() {
        let mut e = entry("u-1", "danoni-5");
        e.charts[0].name = "My edit".into();
        let mut version = e.charts[0].clone();
        version.index = 1;
        // As metadata kept before versions took their source's name.
        version.name = "My edit · without onigiri".into();
        version.derivation = Some(Derivation::WithoutOnigiri { source: 0 });
        e.charts.push(version);
        assert_eq!(chart_name(&e, &e.charts[1]), "My edit");
        assert_eq!(chart_name(&e, &e.charts[0]), "My edit");
    }

    #[test]
    fn bundled_songs_come_first_and_packs_ignore_case() {
        fn listed<'a>(entry: &'a ManifestEntry, pack: Option<&str>) -> Listed<'a> {
            Listed {
                entry,
                pack: pack.map(str::to_string),
                banner: None,
                pack_banner: None,
                background: None,
                jacket: None,
                cd_title: None,
                removable: pack.is_some(),
            }
        }
        let [a, b, c, d] = ["u-1", "bundled", "u-2", "u-3"].map(|id| entry(id, "dance-single"));
        let mut songs = vec![
            listed(&a, Some("Pack")),
            listed(&b, None),
            listed(&c, Some("PACK")),
            listed(&d, Some("Other")),
        ];
        songs[0].pack_banner = Some("pack-cover.png".into());
        let d = select_data(
            &songs,
            &|p| p == "Other",
            &Settings::default(),
            &History::default(),
            false,
            &MenuPlace::default(),
        );
        let ids: Vec<&str> = d.songs.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, vec!["bundled", "u-1", "u-2", "u-3"]);
        let packs: Vec<(Option<&str>, bool)> = d
            .packs
            .iter()
            .map(|p| (p.name.as_deref(), p.rereadable))
            .collect();
        assert_eq!(
            packs,
            vec![(None, false), (Some("Pack"), false), (Some("Other"), true)]
        );
        assert_eq!(d.songs[2].pack.as_deref(), Some("Pack"));
        assert_eq!(d.songs[0].pack, None);
        assert_eq!(d.packs[1].banner.as_deref(), Some("pack-cover.png"));
        assert_eq!(d.songs[1].bpm_text, "120–150");
        // The first visit opens the bundled songs.
        assert_eq!(
            d.closed,
            vec![Some("Pack".to_string()), Some("Other".to_string())]
        );
        assert_eq!(d.styles.len(), 1);
    }

    /// The play history's "Go to the song" (`place::go_to`): song select
    /// built from the place opens the song's pack (closed before) on the
    /// song and its chart, in its style, its search gone.
    #[test]
    fn going_to_a_song_opens_its_pack_on_it() {
        fn listed<'a>(entry: &'a ManifestEntry, pack: Option<&str>) -> Listed<'a> {
            Listed {
                removable: pack.is_some(),
                pack: pack.map(str::to_string),
                ..Listed::bundled(entry)
            }
        }
        let [a, b, c] = ["bundled", "u-1", "u-2"].map(|id| entry(id, "dance-single"));
        let songs = vec![
            listed(&a, None),
            listed(&b, Some("Pack")),
            listed(&c, Some("Other")),
        ];
        let mut place = MenuPlace {
            known: true,
            open: Some(crate::state::place::pack_key(None)),
            song: Some("bundled".into()),
            search: "zzz".into(),
            searched: "zzz".into(),
            closed: Some(vec!["Pack".into(), "Other".into()]),
            ..MenuPlace::default()
        };
        crate::state::place::go_to(&mut place, "u-1", 1, Some("PACK"), "dance-single");
        let d = select_data(
            &songs,
            &|_| false,
            &Settings::default(),
            &History::default(),
            false,
            &place,
        );
        assert_eq!(d.resume, Some(("u-1".into(), Some(1))));
        // The difficulty chosen is the place's, not the chart's: none
        // kept (a place from before it was), none said.
        assert_eq!(d.preferred, None);
        place.difficulty = Some("Challenge".into());
        let chosen = select_data(
            &songs,
            &|_| false,
            &Settings::default(),
            &History::default(),
            false,
            &place,
        );
        assert_eq!(chosen.preferred, Some(Difficulty::Challenge));
        assert_eq!(chosen.resume, d.resume);
        assert_eq!(d.resume_pack.as_deref(), Some("pack:pack"));
        assert_eq!(d.search, "");
        assert_eq!(d.style.as_deref(), Some("dance-single"));
        // Only the song's pack open (the one the place had open closes).
        assert_eq!(d.closed, vec![None, Some("Other".to_string())]);
    }

    /// A song is played (its row no longer "NEW") by a play of any of its
    /// charts, by content or by its id, a quit included; a quit is no
    /// best.
    #[test]
    fn a_song_is_played_by_any_kept_play_of_its_charts() {
        use super::super::history::{ChartKey, Ending, PlaySummary, RECORD_VERSION};
        let mut a = entry("a", "dance-single");
        a.charts[0].digest = Some(ddi_chart::ChartDigest(7));
        let b = entry("b", "dance-single");
        let c = entry("c", "dance-single");
        let songs: Vec<Listed> = [&a, &b, &c].into_iter().map(Listed::bundled).collect();
        let summary = |song: &str, digest: u128| PlaySummary {
            version: RECORD_VERSION,
            chart: ChartKey {
                song: song.into(),
                digest: ddi_chart::ChartDigest(digest),
                index: 0,
            },
            ruleset: ddi_engine::rules::presets::itg().key(),
            time: 1.0,
            autoplay: false,
            ended: Ending::Quit,
            worked: None,
            options: None,
            clock: None,
            rejudged: None,
            rejudge: None,
            origin: None,
        };
        let mut history = History::default();
        // A's chart under another song's id (a pack imported again).
        history.add("1".into(), summary("old-a", 7));
        // B by its id, a chart it no longer has.
        history.add("2".into(), summary("b", 9));
        let d = select_data(
            &songs,
            &|_| false,
            &Settings::default(),
            &history,
            false,
            &MenuPlace::default(),
        );
        let played: Vec<(&str, bool, bool)> = d
            .songs
            .iter()
            .map(|s| (s.id.as_str(), s.played, s.is_new()))
            .collect();
        assert_eq!(
            played,
            vec![("a", true, false), ("b", true, false), ("c", false, true)]
        );
        assert!(d.songs.iter().all(|s| s.charts[0].best.is_none()));
    }

    /// The player model is read only with the history loaded: each chart
    /// then says whether it was played (any assist, these rules), and the
    /// stretch where it is known; without, nothing.
    #[test]
    fn the_player_model_is_read_once_the_history_is_loaded() {
        use super::super::history::model::Stretch;
        use super::super::history::tests::ddi_play;
        let mut a = entry("a", "dance-single");
        a.charts[0].digest = Some(ddi_chart::ChartDigest(7));
        let b = entry("b", "dance-single");
        let songs: Vec<Listed> = [&a, &b].into_iter().map(Listed::bundled).collect();
        let mut played = ddi_play(5_000.0, 0.5);
        played.chart.digest = ddi_chart::ChartDigest(7);
        let mut history = History::default();
        history.add("1".into(), played);
        let data = |player: bool| {
            select_data(
                &songs,
                &|_| false,
                &Settings::default(),
                &history,
                player,
                &MenuPlace::default(),
            )
        };
        assert!(
            data(false)
                .songs
                .iter()
                .all(|s| s.charts[0].facts.is_none())
        );
        let d = data(true);
        let facts = d.songs[0].charts[0].facts.unwrap();
        assert_eq!(facts.last_played, Some(5_000.0));
        // Its one play finished at 50%: A stretch by its own plays.
        assert_eq!(facts.stretch, Stretch::AStretch);
        // B has no digest here: nothing to read.
        assert_eq!(d.songs[1].charts[0].facts, None);
    }

    /// Song select's player model is made again only where the history or
    /// a listed chart's levels changed (cleanup 7, efficiency 3); a list
    /// without it makes none; what it says is what a model made afresh
    /// says. The models made are counted.
    #[test]
    fn the_player_model_is_made_again_only_where_what_it_reads_changed() {
        use super::super::history::model::models_made_for_tests as made;
        use super::super::history::tests::ddi_play;
        let mut a = entry("a", "dance-single");
        a.charts[0].digest = Some(ChartDigest(7));
        let mut b = entry("b", "dance-single");
        b.charts[0].digest = Some(ChartDigest(8));
        let mut b9 = b.clone();
        b9.charts[0].meter = 10;
        let listed = |b: &ManifestEntry| -> Vec<ManifestEntry> { vec![a.clone(), b.clone()] };
        let data = |entries: &[ManifestEntry], history: &History, player: bool| {
            let songs: Vec<Listed> = entries.iter().map(Listed::bundled).collect();
            select_data(
                &songs,
                &|_| false,
                &Settings::default(),
                history,
                player,
                &MenuPlace::default(),
            )
        };
        let play = |time: f64, score: f64, digest: u128| {
            let mut p = ddi_play(time, score);
            p.chart.digest = ChartDigest(digest);
            p
        };
        let plays = [
            ("1", play(5_000.0, 0.5, 7)),
            ("2", play(6_000.0, 0.9, 8)),
            ("3", play(7_000.0, 0.7, 7)),
        ];
        let mut history = History::default();
        for (id, p) in &plays[..2] {
            history.add(id.to_string(), p.clone());
        }
        let start = made();
        let mut counts = Vec::new();
        // Song select, again, then a lookup listing without the model.
        let first = data(&listed(&b), &history, true);
        counts.push(made() - start);
        assert_eq!(data(&listed(&b), &history, true), first);
        counts.push(made() - start);
        assert!(
            data(&listed(&b), &history, false)
                .songs
                .iter()
                .all(|s| s.charts[0].facts.is_none())
        );
        counts.push(made() - start);
        // A play kept.
        history.add(plays[2].0.to_string(), plays[2].1.clone());
        let kept = data(&listed(&b), &history, true);
        assert_ne!(kept, first);
        counts.push(made() - start);
        assert_eq!(data(&listed(&b), &history, true), kept);
        counts.push(made() - start);
        // A chart's level changed in the listing.
        let rated = data(&listed(&b9), &history, true);
        assert_ne!(rated, kept);
        counts.push(made() - start);
        // What a model made afresh says: the same plays in a history of
        // their own.
        let mut again = History::default();
        for (id, p) in &plays {
            again.add(id.to_string(), p.clone());
        }
        let same = data(&listed(&b9), &history, true);
        counts.push(made() - start);
        assert_eq!(data(&listed(&b9), &again, true), same);
        counts.push(made() - start);
        assert!(same.songs.iter().all(|s| s.charts[0].facts.is_some()));
        assert_eq!(counts, [1, 1, 1, 2, 2, 3, 3, 4], "models made");
    }
}
