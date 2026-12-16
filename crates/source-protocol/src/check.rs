//! A plugin's messages held to version 1's limits, and its Hello to its
//! manifest. The app runs these on everything a plugin sends; a plugin
//! (the SDK) may run them on what it is about to send.

use std::collections::{BTreeMap, BTreeSet};

use crate::limits::*;
use crate::manifest::{Manifest, is_web_link, name_problem};
use crate::message::*;
use crate::text::{clean, text_problem};

/// Why `id` (an item's, a node's, a scope's, a filter's) is not one, or
/// `None`.
pub fn id_problem(what: &str, id: &str) -> Option<String> {
    if id.is_empty() || id.len() > MAX_ID_BYTES || id.chars().any(char::is_control) {
        return Some(format!(
            "{what}: empty, over {MAX_ID_BYTES} bytes or with control characters"
        ));
    }
    None
}

/// Why `path` is not a fetched file's path inside its item: relative,
/// `/`-separated, each part a plain name (no `.`, `..`, empty part, `\`,
/// `:` or control character), at most [`MAX_PATH_BYTES`] and
/// [`MAX_PATH_DEPTH`] parts, and each part a name every system keeps as
/// it is written ([`portable_part`]).
pub fn path_problem(path: &str) -> Option<&'static str> {
    existing_path_problem(path).or_else(|| {
        (!path.split('/').all(portable_part))
            .then_some("a part some systems would not keep as named")
    })
}

/// Why `id` is not a song's id in a plugin's own store (`managed`), or
/// `None`: ASCII letters, digits, `.`, `_` and `-`, a letter or digit
/// first, at most [`MAX_SONG_ID_BYTES`]. The game keeps the player's
/// bests, offsets and hidden songs by it, and names files by it (a
/// preview's), so nothing else is taken.
pub fn song_id_problem(id: &str) -> Option<&'static str> {
    let ok = !id.is_empty()
        && id.len() <= MAX_SONG_ID_BYTES
        && id.starts_with(|c: char| c.is_ascii_alphanumeric())
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    (!ok).then_some("a song id: ASCII letters, digits, `.`, `_` and `-`, a letter or digit first, at most 128 bytes")
}

/// Why `song` is not a song of a snapshot of version 1, or `None`: its
/// id ([`song_id_problem`]), its folder a plain relative path
/// ([`existing_path_problem`]: the store's folders are where they are),
/// its pack an item's text.
pub fn managed_song_problem(song: &ManagedSong) -> Option<String> {
    if let Some(p) = song_id_problem(&song.id) {
        return Some(format!("{:?}: {p}", song.id));
    }
    if let Some(p) = existing_path_problem(&song.folder) {
        return Some(format!("{:?}'s folder: {p}", song.id));
    }
    opt_text("pack", &song.pack, MAX_ITEM_TEXT_CHARS)
}

/// Why `delivery` does not answer a fetch asked as `deliver`, or `None`:
/// a fetch given a cache folder is answered `Cached` alone (its files
/// written there), or `Managed` (kept in the plugin's own store, which
/// leaves the folder unused); any other never `Cached`.
pub fn delivery_problem(deliver: &Deliver, delivery: &Delivery) -> Option<&'static str> {
    match (deliver, delivery) {
        (_, Delivery::Managed { .. }) => None,
        (Deliver::CacheDir { .. }, Delivery::Cached { .. }) => None,
        (Deliver::CacheDir { .. }, _) => Some(
            "this fetch was given a cache folder: write its files there and answer them cached",
        ),
        (Deliver::Memory { .. }, Delivery::Cached { .. }) => {
            Some("this fetch was given no cache folder: stream its files")
        }
        (Deliver::Memory { .. }, _) => None,
    }
}

/// Whether `part`, a file or folder name, is one every system keeps as
/// named: no dot or space at its end (Windows drops them, and `a.` is
/// `a` there) and none of Windows' device names (`CON`, `PRN`, `AUX`,
/// `NUL`, `COM1`–`COM9`, `LPT1`–`LPT9`, in any case, with or without an
/// extension: `NUL.ogg` opens the device). The library's
/// `ddi_library::path::portable_name` makes names so; this refuses the
/// rest.
pub fn portable_part(part: &str) -> bool {
    if part.ends_with('.') || part.ends_with(char::is_whitespace) {
        return false;
    }
    let stem = part.split('.').next().unwrap_or("").trim_end();
    let upper = stem.to_ascii_uppercase();
    let device = matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (upper.len() == 4
            && matches!(&upper[..3], "COM" | "LPT")
            && matches!(upper.as_bytes()[3], b'1'..=b'9'));
    !device
}

/// Why `path`, a file that already is where it is (in a folder the host
/// walks: a cached delivery, an item in place), is no path inside its
/// item: [`path_problem`]'s rules but for what only a file yet to be
/// written needs.
pub fn existing_path_problem(path: &str) -> Option<&'static str> {
    if path.is_empty() || path.len() > MAX_PATH_BYTES {
        return Some("empty or too long");
    }
    let mut depth = 0;
    for part in path.split('/') {
        depth += 1;
        if part.is_empty() || part == "." || part == ".." {
            return Some("not a plain relative path");
        }
        if part
            .chars()
            .any(|c| c.is_control() || matches!(c, '\\' | ':') || crate::text::is_bidi_control(c))
        {
            return Some("a part with a character no file name takes here");
        }
    }
    if depth > MAX_PATH_DEPTH {
        return Some("too deep");
    }
    None
}

fn opt_text(what: &str, text: &Option<String>, max: usize) -> Option<String> {
    let t = text.as_deref()?;
    text_problem(t, max).map(|p| format!("{what}: {p}"))
}

/// Why `item` is not an item's metadata of version 1, or `None`.
pub fn item_problem(item: &ItemMeta) -> Option<String> {
    if let Some(p) = id_problem("item id", &item.id) {
        return Some(p);
    }
    if let Some(p) = text_problem(&item.title, MAX_ITEM_TEXT_CHARS) {
        return Some(format!("title: {p}"));
    }
    for (what, text) in [
        ("subtitle", &item.subtitle),
        ("artist", &item.artist),
        ("title_translit", &item.title_translit),
        ("subtitle_translit", &item.subtitle_translit),
        ("artist_translit", &item.artist_translit),
        ("pack", &item.pack),
        ("license", &item.license),
        ("attribution", &item.attribution),
        ("updated", &item.updated),
    ] {
        if let Some(p) = opt_text(what, text, MAX_ITEM_TEXT_CHARS) {
            return Some(p);
        }
    }
    if item.charts.len() > MAX_CHARTS {
        return Some(format!("more than {MAX_CHARTS} charts"));
    }
    for chart in &item.charts {
        let style_ok = !chart.style.is_empty()
            && chart.style.len() <= 64
            && chart
                .style
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'));
        if !style_ok {
            return Some("a chart's style is not a layout id".into());
        }
        if chart.meter.is_some_and(|m| m > 1000) {
            return Some("a chart's meter past 1000".into());
        }
        for (what, text) in [("chart name", &chart.name), ("chart author", &chart.author)] {
            if let Some(p) = opt_text(what, text, MAX_LABEL_CHARS) {
                return Some(p);
            }
        }
    }
    if item
        .length
        .is_some_and(|l| !l.is_finite() || !(0.0..=86_400.0).contains(&l))
    {
        return Some("length: seconds, at most a day".into());
    }
    if item
        .bpm
        .is_some_and(|[a, b]| !a.is_finite() || !b.is_finite() || a <= 0.0 || a > b || b > 1e6)
    {
        return Some("bpm: the lowest and the highest, positive".into());
    }
    if item.page.as_deref().is_some_and(|p| !is_web_link(p)) {
        return Some("page: not an http or https link".into());
    }
    if let Some(p) = item
        .revision
        .as_deref()
        .and_then(|r| id_problem("revision", r))
    {
        return Some(p);
    }
    if item.song_key.as_deref().is_some_and(|k| !is_song_key(k)) {
        return Some("song_key: `s1:` and 16 hex digits".into());
    }
    None
}

/// The game's `song_key` shape: `s1:` and 16 lowercase hex digits.
pub fn is_song_key(key: &str) -> bool {
    key.strip_prefix("s1:").is_some_and(|h| {
        h.len() == 16
            && h.chars()
                .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
    })
}

/// Why `node` is not a node of version 1, or `None`.
pub fn node_problem(node: &Node) -> Option<String> {
    id_problem("node id", &node.id).or_else(|| {
        text_problem(&node.title, MAX_ITEM_TEXT_CHARS).map(|p| format!("node title: {p}"))
    })
}

/// Why `filters` are not a version 1 declaration, or `None`.
pub fn filters_problem(filters: &[Filter]) -> Option<String> {
    if filters.len() > MAX_FILTERS {
        return Some(format!("more than {MAX_FILTERS} filters"));
    }
    let mut ids = BTreeSet::new();
    for f in filters {
        if let Some(p) = id_problem("filter id", &f.id) {
            return Some(p);
        }
        if !ids.insert(&f.id) {
            return Some(format!("filter {:?} declared twice", f.id));
        }
        if let Some(p) = f.label.problem(MAX_LABEL_CHARS) {
            return Some(format!("filter {:?}'s label: {p}", f.id));
        }
        match &f.kind {
            FilterKind::Text { max_chars } => {
                if max_chars.is_some_and(|m| m == 0 || m as usize > MAX_FILTER_TEXT_CHARS) {
                    return Some(format!("filter {:?}: max_chars out of range", f.id));
                }
            }
            FilterKind::Choice { choices, .. } => {
                if choices.is_empty() || choices.len() > MAX_CHOICES {
                    return Some(format!("filter {:?}: 1 to {MAX_CHOICES} choices", f.id));
                }
                let mut seen = BTreeSet::new();
                for c in choices {
                    if let Some(p) = id_problem("choice id", &c.id) {
                        return Some(p);
                    }
                    if !seen.insert(&c.id) {
                        return Some(format!("filter {:?}: a choice twice", f.id));
                    }
                    if let Some(p) = c.label.problem(MAX_LABEL_CHARS) {
                        return Some(format!("filter {:?}'s choice: {p}", f.id));
                    }
                }
            }
            FilterKind::Range { min, max, step, .. } => {
                let finite = min.is_finite() && max.is_finite() && step.is_finite();
                if !finite || min >= max || *step <= 0.0 || (max - min) / step > 1e6 {
                    return Some(format!("filter {:?}: not a range", f.id));
                }
            }
            FilterKind::Toggle {} => {}
        }
    }
    None
}

/// Why `values` are not values of `filters` (the app's own, before a
/// search is sent; a plugin may check what it is given), or `None`.
pub fn filter_values_problem(
    filters: &[Filter],
    values: &BTreeMap<String, FilterValue>,
) -> Option<String> {
    for (id, value) in values {
        let Some(filter) = filters.iter().find(|f| &f.id == id) else {
            return Some(format!("no filter {id:?}"));
        };
        let ok = match (&filter.kind, value) {
            (FilterKind::Text { max_chars }, FilterValue::Text { value }) => {
                let max = max_chars.map_or(MAX_FILTER_TEXT_CHARS, |m| m as usize);
                value.chars().count() <= max.min(MAX_FILTER_TEXT_CHARS)
            }
            (FilterKind::Choice { multiple, choices }, FilterValue::Choice { values }) => {
                (*multiple || values.len() <= 1)
                    && values.len() <= choices.len()
                    && values.iter().all(|v| choices.iter().any(|c| &c.id == v))
            }
            (FilterKind::Range { min, max, .. }, FilterValue::Range { min: lo, max: hi }) => {
                let inside =
                    |v: &Option<f64>| v.is_none_or(|v| v.is_finite() && (*min..=*max).contains(&v));
                inside(lo) && inside(hi) && !matches!((lo, hi), (Some(a), Some(b)) if a > b)
            }
            (FilterKind::Toggle {}, FilterValue::Toggle { .. }) => true,
            _ => false,
        };
        if !ok {
            return Some(format!("filter {id:?}: a value it does not take"));
        }
    }
    None
}

/// Why `message` (with an attachment of `attachment` bytes) breaks
/// version 1's limits, or `None`. What it means in its operation (which
/// operation, in what order) is the host's to check.
pub fn plugin_message_problem(message: &PluginMessage) -> Option<String> {
    if message.op() == Some(0) {
        return Some("operation 0".into());
    }
    match message {
        PluginMessage::Hello {
            features,
            plugin,
            filters,
            ..
        } => {
            if features.len() > MAX_FEATURES
                || features
                    .iter()
                    .any(|f| f.is_empty() || f.len() > MAX_FEATURE_BYTES)
            {
                return Some("features: too many or too long".into());
            }
            name_problem("plugin version", &plugin.version).or_else(|| filters_problem(filters))
        }
        PluginMessage::Opened { scope, title, .. } => id_problem("scope", scope).or_else(|| {
            title
                .as_ref()
                .and_then(|t| t.problem(MAX_LABEL_CHARS))
                .map(|p| format!("scope title: {p}"))
        }),
        PluginMessage::Results { items, .. } => {
            if items.is_empty() || items.len() > MAX_PAGE as usize {
                return Some("results: 1 to a page of items".into());
            }
            items.iter().find_map(item_problem)
        }
        PluginMessage::Nodes { nodes, .. } => {
            if nodes.is_empty() || nodes.len() > MAX_PAGE as usize {
                return Some("nodes: 1 to a page".into());
            }
            nodes.iter().find_map(node_problem)
        }
        PluginMessage::Done { cursor, .. } => cursor.as_deref().and_then(|c| {
            (c.is_empty() || c.len() > MAX_CURSOR_BYTES || c.chars().any(char::is_control))
                .then(|| "cursor: empty, too long or with control characters".into())
        }),
        PluginMessage::Item { item, .. } => item_problem(item),
        PluginMessage::Progress {
            done, total, bytes, ..
        } => {
            let _ = bytes;
            match (done, total) {
                (Some(d), Some(t)) if d > t => Some("progress: done past total".into()),
                _ => None,
            }
        }
        PluginMessage::File {
            path, size, offset, ..
        } => path_problem(path)
            .map(|p| format!("file path: {p}"))
            .or_else(|| (offset > size).then(|| "file: offset past its size".into())),
        PluginMessage::Fetched { delivery, .. } => match delivery {
            Delivery::Archive { path, .. } => {
                path_problem(path).map(|p| format!("archive path: {p}"))
            }
            Delivery::InPlace { path } => {
                (!path.is_absolute()).then(|| "in_place: not an absolute path".into())
            }
            Delivery::Managed { songs, unchanged } => {
                if songs.len().saturating_add(unchanged.len()) > MAX_SONGS {
                    return Some(format!("managed: more than {MAX_SONGS} songs"));
                }
                let mut seen = BTreeSet::new();
                for id in songs.iter().chain(unchanged) {
                    if let Some(p) = song_id_problem(id) {
                        return Some(format!("managed: {p}"));
                    }
                    if !seen.insert(id) {
                        return Some("managed: a song twice".into());
                    }
                }
                None
            }
            Delivery::Files { .. } | Delivery::Cached { .. } => None,
        },
        PluginMessage::SnapshotBegin { revision, .. } => revision
            .as_deref()
            .and_then(|r| id_problem("snapshot revision", r)),
        PluginMessage::SnapshotSong { song, .. } => managed_song_problem(song),
        PluginMessage::SnapshotEnd { count, .. } => (*count as usize > MAX_MANAGED_SONGS)
            .then(|| format!("snapshot: more than {MAX_MANAGED_SONGS} songs")),
        PluginMessage::Failed { detail, .. } => detail
            .as_deref()
            .is_some_and(|d| d.len() > MAX_DETAIL_BYTES)
            .then(|| format!("detail: over {MAX_DETAIL_BYTES} bytes")),
        PluginMessage::Bye {} => None,
    }
}

/// What a plugin's Hello means for the app.
#[derive(Clone, Debug, PartialEq)]
pub struct Accepted {
    pub protocol: u32,
    /// What the app will offer: the Hello's, less the reserved.
    pub capabilities: BTreeSet<Capability>,
    pub inputs: BTreeSet<InputKind>,
    pub filters: Vec<Filter>,
}

/// Why a Hello is not taken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HelloProblem {
    /// No version in common: the plugin speaks newer ones than the app
    /// (`plugin_newer`; "this plugin needs a newer version of the game")
    /// or only older ones.
    Incompatible { plugin_newer: bool },
    /// It is not what its manifest says, or breaks the limits.
    Invalid(String),
}

/// A plugin's Hello against its manifest and the versions the app speaks.
pub fn accept_hello(
    message: &PluginMessage,
    manifest: &Manifest,
    app_versions: &[u32],
) -> Result<Accepted, HelloProblem> {
    let PluginMessage::Hello {
        protocol,
        features,
        plugin,
        capabilities,
        inputs,
        filters,
    } = message
    else {
        return Err(HelloProblem::Invalid("not a Hello".into()));
    };
    if !app_versions.contains(protocol) {
        let newest = app_versions.iter().copied().max().unwrap_or(0);
        return Err(HelloProblem::Incompatible {
            plugin_newer: *protocol > newest,
        });
    }
    let invalid = |s: String| HelloProblem::Invalid(s);
    if let Some(p) = plugin_message_problem(message) {
        return Err(invalid(p));
    }
    if !manifest.protocol.contains(protocol) {
        return Err(invalid(format!(
            "version {protocol} is not in its manifest"
        )));
    }
    if plugin.id != manifest.id || plugin.version != manifest.version {
        return Err(invalid("its id or version is not its manifest's".into()));
    }
    if capabilities.len() > 16 || inputs.len() > 8 {
        return Err(invalid("too many capabilities or inputs".into()));
    }
    if let Some(c) = capabilities
        .iter()
        .find(|c| !manifest.capabilities.contains(c))
    {
        return Err(invalid(format!("{c:?} is not in its manifest")));
    }
    if let Some(i) = inputs.iter().find(|i| !manifest.inputs.contains(i)) {
        return Err(invalid(format!("input {i:?} is not in its manifest")));
    }
    let capabilities: BTreeSet<Capability> = capabilities
        .iter()
        .copied()
        .filter(|c| !c.reserved())
        .collect();
    if capabilities.contains(&Capability::Input) == inputs.is_empty() {
        return Err(invalid(
            "inputs listed exactly when the input capability is".into(),
        ));
    }
    if !filters.is_empty() && !capabilities.contains(&Capability::Filters) {
        return Err(invalid("filters without the filters capability".into()));
    }
    // A minor addition: declared with the feature that adds it.
    if capabilities.contains(&Capability::Managed)
        && !features.iter().any(|f| f == crate::FEATURE_MANAGED)
    {
        return Err(invalid("managed without the managed feature".into()));
    }
    Ok(Accepted {
        protocol: *protocol,
        capabilities,
        inputs: inputs.iter().copied().collect(),
        filters: filters.clone(),
    })
}

/// A plugin's text as the app shows it: cleaned ([`clean`]).
pub fn shown(text: &str) -> String {
    clean(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::Text;

    #[test]
    fn paths_stay_inside_their_item() {
        for ok in [
            "song.ssc",
            "Pack/Song/music.ogg",
            "a b/c (1).png",
            "曲/曲.ssc",
        ] {
            assert_eq!(path_problem(ok), None, "{ok}");
        }
        for bad in [
            "",
            "/etc/passwd",
            "../x",
            "a/../../x",
            "a//b",
            "./a",
            "a\\b",
            "C:x",
            "a\0b",
            "a/\u{202E}b",
        ] {
            assert!(path_problem(bad).is_some(), "{bad:?}");
        }
        assert!(path_problem("a/".repeat(17).trim_end_matches('/')).is_some());
        assert!(path_problem(&"x".repeat(MAX_PATH_BYTES + 1)).is_some());
    }

    /// A file the host writes is named the same on every system: a part
    /// Windows would change (a dot or a space at its end, dropped) or
    /// open as a device (`CON`, `NUL.ogg`, `com1.txt`) is refused, as the
    /// library's own `portable_name` keeps them out of names it makes
    /// (code review 2's suspicion). A file that already is where it is
    /// keeps its name.
    #[test]
    fn a_file_to_write_has_a_name_every_system_keeps() {
        for bad in [
            "CON",
            "Song/nul.ogg",
            "Song/Com1.txt",
            "lpt9",
            "Prn.ssc",
            "Song./song.ssc",
            "Wait.../song.ssc",
            "song.ssc ",
            "Song /song.ssc",
            "aux .ogg",
        ] {
            assert!(path_problem(bad).is_some(), "{bad:?}");
            assert_eq!(existing_path_problem(bad), None, "{bad:?}");
        }
        for ok in [
            "console.ssc",
            "Song/com10.txt",
            "con1.ogg",
            "nul_.ogg",
            "a.b/c",
            "lptx",
        ] {
            assert_eq!(path_problem(ok), None, "{ok}");
        }
    }

    #[test]
    fn items_past_the_limits_are_refused() {
        let ok = ItemMeta {
            id: "song-1".into(),
            title: "Song".into(),
            song_key: Some("s1:0123456789abcdef".into()),
            page: Some("https://songs.example/1".into()),
            bpm: Some([120.0, 180.0]),
            ..Default::default()
        };
        assert_eq!(item_problem(&ok), None);
        let bad: [fn(&mut ItemMeta); 7] = [
            |i| i.id = "x".repeat(MAX_ID_BYTES + 1),
            |i| i.title = "x".repeat(MAX_ITEM_TEXT_CHARS + 1),
            |i| i.title = "\u{0007}".into(),
            |i| i.page = Some("file:///etc".into()),
            |i| i.song_key = Some("s1:XYZ".into()),
            |i| i.bpm = Some([200.0, 100.0]),
            |i| i.length = Some(f64::INFINITY),
        ];
        for (n, f) in bad.iter().enumerate() {
            let mut item = ok.clone();
            f(&mut item);
            assert!(item_problem(&item).is_some(), "case {n}");
        }
        let page = PluginMessage::Results {
            op: 1,
            items: vec![ok; MAX_PAGE as usize + 1],
        };
        assert!(plugin_message_problem(&page).is_some());
    }

    #[test]
    fn filter_values_follow_their_declaration() {
        let filters = vec![
            Filter {
                id: "level".into(),
                label: Text::en("Level"),
                kind: FilterKind::Range {
                    min: 1.0,
                    max: 20.0,
                    step: 1.0,
                    unit: Unit::Meter,
                },
            },
            Filter {
                id: "style".into(),
                label: Text::en("Style"),
                kind: FilterKind::Choice {
                    multiple: false,
                    choices: vec![
                        Choice {
                            id: "single".into(),
                            label: Text::en("Single"),
                        },
                        Choice {
                            id: "double".into(),
                            label: Text::en("Double"),
                        },
                    ],
                },
            },
        ];
        assert_eq!(filters_problem(&filters), None);
        let values = |v: Vec<(&str, FilterValue)>| {
            v.into_iter()
                .map(|(k, v)| (k.to_string(), v))
                .collect::<BTreeMap<_, _>>()
        };
        assert_eq!(
            filter_values_problem(
                &filters,
                &values(vec![(
                    "level",
                    FilterValue::Range {
                        min: Some(3.0),
                        max: None
                    }
                )])
            ),
            None
        );
        for bad in [
            values(vec![(
                "level",
                FilterValue::Range {
                    min: Some(30.0),
                    max: None,
                },
            )]),
            values(vec![(
                "style",
                FilterValue::Choice {
                    values: vec!["single".into(), "double".into()],
                },
            )]),
            values(vec![("style", FilterValue::Toggle { value: true })]),
            values(vec![("nope", FilterValue::Toggle { value: true })]),
        ] {
            assert!(filter_values_problem(&filters, &bad).is_some());
        }
    }

    /// A snapshot's song: an id the game may keep bests and offsets by
    /// and name a file with, a folder inside its store, a pack of an
    /// item's length; a managed delivery's ids the same, each once.
    #[test]
    fn a_kept_songs_id_and_folder_stay_plain() {
        let song = |id: &str, folder: &str| ManagedSong {
            id: id.into(),
            folder: folder.into(),
            pack: None,
        };
        for ok in [
            song("u-0123456789abcdef", "songs/a"),
            song("Kept.Song_2", "transactions/t1/songs/u-1"),
            song(&"a".repeat(MAX_SONG_ID_BYTES), "x"),
        ] {
            assert_eq!(managed_song_problem(&ok), None, "{ok:?}");
        }
        for bad in [
            song("", "a"),
            song(".hidden", "a"),
            song("-x", "a"),
            song("../x", "a"),
            song("a/b", "a"),
            song("a b", "a"),
            song("src:0123:1", "a"),
            song("é", "a"),
            song(&"a".repeat(MAX_SONG_ID_BYTES + 1), "a"),
            song("a", ""),
            song("a", "/abs"),
            song("a", "../out"),
            song("a", "songs/../../out"),
            song("a", "songs\\x"),
        ] {
            assert!(managed_song_problem(&bad).is_some(), "{bad:?}");
        }
        let long_pack = ManagedSong {
            pack: Some("p".repeat(MAX_ITEM_TEXT_CHARS + 1)),
            ..song("a", "a")
        };
        assert!(managed_song_problem(&long_pack).is_some());
        let fetched_with = |songs: Vec<&str>, unchanged: Vec<&str>| PluginMessage::Fetched {
            op: 1,
            delivery: Delivery::Managed {
                songs: songs.into_iter().map(String::from).collect(),
                unchanged: unchanged.into_iter().map(String::from).collect(),
            },
        };
        let fetched = |songs: Vec<&str>| fetched_with(songs, vec![]);
        assert_eq!(plugin_message_problem(&fetched(vec!["a", "b"])), None);
        // The item's songs as they were: checked as its new ones, and
        // counted with them.
        assert_eq!(
            plugin_message_problem(&fetched_with(vec!["a"], vec!["b", "c"])),
            None
        );
        let many: Vec<String> = (0..MAX_SONGS).map(|n| format!("s{n}")).collect();
        let many: Vec<&str> = many.iter().map(String::as_str).collect();
        assert_eq!(
            plugin_message_problem(&fetched_with(vec![], many.clone())),
            None
        );
        assert!(plugin_message_problem(&fetched_with(vec!["a"], many)).is_some());
        assert!(plugin_message_problem(&fetched(vec!["a", "a"])).is_some());
        assert!(plugin_message_problem(&fetched_with(vec!["a"], vec!["a"])).is_some());
        assert!(plugin_message_problem(&fetched_with(vec![], vec!["b", "b"])).is_some());
        assert!(plugin_message_problem(&fetched(vec!["../a"])).is_some());
        assert!(plugin_message_problem(&fetched_with(vec![], vec!["../a"])).is_some());
        let end = PluginMessage::SnapshotEnd {
            op: 1,
            count: MAX_MANAGED_SONGS as u32 + 1,
        };
        assert!(plugin_message_problem(&end).is_some());
        // Kept in the store answers either delivery the game asked for.
        let kept = Delivery::Managed {
            songs: vec![],
            unchanged: vec![],
        };
        assert_eq!(
            delivery_problem(&Deliver::Memory { budget: 1 }, &kept),
            None
        );
        assert_eq!(
            delivery_problem(&Deliver::CacheDir { path: "/c".into() }, &kept),
            None
        );
    }

    /// `managed` is a minor addition: declared with its feature in the
    /// Hello, in a manifest whose songs may be kept.
    #[test]
    fn managed_comes_with_its_feature_and_keeps_its_songs() {
        let manifest = |reach: &str| -> Manifest {
            serde_json::from_value(serde_json::json!({
                "id": "p", "name": {"en": "P"}, "publisher": "Q", "version": "1",
                "protocol": [1], "executable": "p", "capabilities": ["fetch", "managed"],
                "reach": reach,
            }))
            .unwrap()
        };
        assert_eq!(manifest("keep").problem(), None);
        assert!(manifest("rooms").problem().is_some());
        assert!(manifest("play").problem().is_some());
        let hello = |features: Vec<String>| PluginMessage::Hello {
            protocol: 1,
            features,
            plugin: PluginInfo {
                id: "p".into(),
                version: "1".into(),
            },
            capabilities: vec![Capability::Fetch, Capability::Managed],
            inputs: vec![],
            filters: vec![],
        };
        let ok = accept_hello(
            &hello(vec![crate::FEATURE_MANAGED.into()]),
            &manifest("keep"),
            &[1],
        )
        .unwrap();
        assert!(ok.capabilities.contains(&Capability::Managed));
        assert!(matches!(
            accept_hello(&hello(vec![]), &manifest("keep"), &[1]),
            Err(HelloProblem::Invalid(_))
        ));
    }

    #[test]
    fn a_hello_must_be_what_its_manifest_says() {
        let manifest: Manifest = serde_json::from_value(serde_json::json!({
            "id": "p", "name": {"en": "P"}, "publisher": "Q", "version": "1",
            "protocol": [1], "executable": "p", "capabilities": ["search", "fetch", "upload"],
        }))
        .unwrap();
        let hello = |protocol, capabilities: Vec<Capability>, id: &str| PluginMessage::Hello {
            protocol,
            features: vec![],
            plugin: PluginInfo {
                id: id.into(),
                version: "1".into(),
            },
            capabilities,
            inputs: vec![],
            filters: vec![],
        };
        let ok = accept_hello(
            &hello(1, vec![Capability::Search, Capability::Upload], "p"),
            &manifest,
            &[1],
        )
        .unwrap();
        assert_eq!(ok.capabilities, BTreeSet::from([Capability::Search]));
        assert_eq!(
            accept_hello(&hello(2, vec![], "p"), &manifest, &[1]),
            Err(HelloProblem::Incompatible { plugin_newer: true })
        );
        assert_eq!(
            accept_hello(&hello(1, vec![], "p"), &manifest, &[2, 3]),
            Err(HelloProblem::Incompatible {
                plugin_newer: false
            })
        );
        assert!(matches!(
            accept_hello(&hello(1, vec![Capability::Browse], "p"), &manifest, &[1]),
            Err(HelloProblem::Invalid(_))
        ));
        assert!(matches!(
            accept_hello(&hello(1, vec![Capability::Search], "q"), &manifest, &[1]),
            Err(HelloProblem::Invalid(_))
        ));
    }
}
