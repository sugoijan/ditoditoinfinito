//! Songs shared by link (`docs/plans/shared-songs.md`): what both shells
//! agree on without the web's record types. A share is named by a short
//! id; its songs are `shared:<id>:<n>` to the library and the history.
//! The wire contract the private Worker keeps too (ids, limits, the
//! documents, routes, upload grants) is `ddi_share_protocol`, re-exported
//! here so the game's callers name it as before.

pub use ddi_share_protocol::*;

mod upload;
pub use upload::{Step, Told, Upload};

/// How long a share has left at `now` (Unix seconds), in a few words;
/// `None` when it never expires.
pub fn expires_in(expires_at: Option<f64>, now: f64) -> Option<String> {
    let left = expires_at? - now;
    Some(if left <= 0.0 {
        "expired".into()
    } else if left < 3600.0 {
        format!("expires in {} min", (left / 60.0).ceil() as i64)
    } else if left < 86_400.0 {
        format!("expires in {} h", (left / 3600.0).ceil() as i64)
    } else {
        format!("expires in {} days", (left / 86_400.0).ceil() as i64)
    })
}

use serde_json::Value;

use crate::manifest::ManifestEntry;

/// What went wrong reading, making, listing or deleting a share
/// (`docs/plans/localization.md`, step 4), on either shell: a value the
/// screens word (`ddi_ui::screens::failures::share_text`). `Display` is
/// English, for the logs and the terminal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShareError {
    /// No share has this id (a 404), or it had and it expired (a 410).
    Gone { expired: bool },
    /// No upload token is set.
    NoToken,
    /// Nothing was chosen to share.
    Nothing,
    /// The server refused the upload token (401, 403).
    TokenRefused,
    /// Too large to share (413).
    TooLarge,
    /// Forever asked with an uploader's token: the administrator's alone
    /// (`400 expiry_admin_only`, since 2026-11-26).
    ForeverAdminOnly,
    /// A song a source fetched whose source allows playing it on this
    /// computer only, asked to go to a room (desktop's backstop,
    /// `docs/plans/source-plugins.md`, "How far a song may go").
    NotForRooms,
    /// Another answer the server gave: its status, and its body when it
    /// is short.
    Status { status: u16, body: Option<String> },
    /// The connection or the system failed: what was being done (in
    /// English, for the logs alone) and what the system said.
    Failed { doing: &'static str, error: String },
    /// The server's answer did not read: what the reader said.
    Answer(String),
    /// A song's chart could not be read for an upload: the song's title.
    NoChart(String),
    /// A file's path is one a share cannot keep (checked before an
    /// upload, [`check_path`]; the server refuses the whole share for
    /// it): the path.
    BadPath(String),
    /// A song or one of its files failed: its name, and why.
    In {
        name: String,
        error: Box<ShareError>,
    },
}

impl ShareError {
    /// `error`, which happened to `name` (a song, a file).
    pub fn of(name: impl Into<String>, error: ShareError) -> ShareError {
        ShareError::In {
            name: name.into(),
            error: Box::new(error),
        }
    }

    /// What failed while `doing` (for the logs), the system's words kept:
    /// for `map_err`.
    pub fn failed<E: std::fmt::Display>(doing: &'static str) -> impl FnOnce(E) -> ShareError {
        move |e| ShareError::Failed {
            doing,
            error: e.to_string(),
        }
    }

    /// The failure itself, under the names it happened to.
    pub fn root(&self) -> &ShareError {
        match self {
            ShareError::In { error, .. } => error.root(),
            e => e,
        }
    }
}

impl std::fmt::Display for ShareError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ShareError::Gone { .. } => f.write_str("This link doesn't exist or has expired."),
            ShareError::NoToken => {
                f.write_str("Set the upload token under Options → Data and privacy first.")
            }
            ShareError::Nothing => f.write_str("Nothing to share."),
            ShareError::TokenRefused => f.write_str("the upload token was refused"),
            ShareError::TooLarge => {
                f.write_str("too large to share (2 GB a share, 512 MB a file, 200 songs)")
            }
            ShareError::ForeverAdminOnly => f.write_str(
                "only an administrator's token can share forever (choose 1 month or less)",
            ),
            ShareError::NotForRooms => {
                f.write_str("its source allows playing it on this computer only")
            }
            ShareError::Status { status, body } => match body {
                Some(b) => write!(f, "HTTP {status}: {b}"),
                None => write!(f, "HTTP {status}"),
            },
            ShareError::Failed { doing, error } => write!(f, "{doing}: {error}"),
            ShareError::Answer(e) => write!(f, "the server's answer: {e}"),
            ShareError::NoChart(title) => write!(f, "{title}: its chart could not be read"),
            ShareError::BadPath(path) => write!(f, "{path}: a path a share cannot keep"),
            ShareError::In { name, error } => write!(f, "{name}: {error}"),
        }
    }
}

/// The share's being gone, when `status` says so (a 404, or a 410 for
/// one expired).
pub fn gone_of(status: u16) -> Option<ShareError> {
    match status {
        404 => Some(ShareError::Gone { expired: false }),
        410 => Some(ShareError::Gone { expired: true }),
        _ => None,
    }
}

/// The server's refusal of an upload, a listing or a deletion (`status`
/// not a success), with its `body` when it is short.
pub fn refusal(status: u16, body: Option<&str>) -> ShareError {
    match status {
        401 | 403 => ShareError::TokenRefused,
        413 => ShareError::TooLarge,
        400 if body.map(str::trim) == Some(refusals::EXPIRY_ADMIN_ONLY) => {
            ShareError::ForeverAdminOnly
        }
        status => ShareError::Status {
            status,
            body: body
                .filter(|b| !b.is_empty() && b.len() < 200)
                .map(str::to_string),
        },
    }
}

/// The server's refusal of an upload made under a room's grant
/// (`Authorization: Grant`): a grant's own refusal keeps its code
/// (`refusals`, the body) so the room's client can tell an expired grant,
/// which it renews, from the rest; anything else as [`refusal`].
pub fn grant_refusal(status: u16, body: Option<&str>) -> ShareError {
    let code = body.map(str::trim).filter(|b| {
        [
            refusals::GRANT_EXPIRED,
            refusals::GRANT_INVALID,
            refusals::GRANT_SCOPE,
            refusals::GRANT_LIMITS,
            refusals::GRANT_USED,
        ]
        .contains(b)
    });
    match code {
        Some(code) => ShareError::Status {
            status,
            body: Some(code.to_string()),
        },
        None => refusal(status, body),
    }
}

/// The upload's grant expired (ask the room for another and upload
/// again).
pub fn grant_expired(e: &ShareError) -> bool {
    matches!(
        e.root(),
        ShareError::Status { status: 401, body: Some(b) } if b == refusals::GRANT_EXPIRED
    )
}

/// A size in a few words ("12 MB").
pub fn size_text(bytes: f64) -> String {
    if bytes >= 1e9 {
        format!("{:.1} GB", bytes / 1e9)
    } else if bytes >= 1e6 {
        format!("{:.0} MB", bytes / 1e6)
    } else if bytes >= 1e3 {
        format!("{:.0} kB", bytes / 1e3)
    } else {
        format!("{bytes:.0} B")
    }
}

/// The entry and the pack of a song's record.
pub fn record_entry(record: &Value) -> Option<(ManifestEntry, String)> {
    let entry = serde_json::from_value(record.get("entry")?.clone()).ok()?;
    let pack = record
        .get("pack")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    Some((entry, pack))
}

/// A song's record for a share, as the web stores a song (its
/// `ImportedSong`: the entry, the pack, when and how much).
pub fn record_of(entry: &ManifestEntry, pack: &str, now_ms: f64, bytes: f64) -> Value {
    serde_json::json!({
        "entry": entry,
        "pack": pack,
        "dir": "",
        "imported": now_ms,
        "bytes": bytes,
    })
}

/// The files of a song as a share lists them, `(stored, named)`: the
/// path the web stores and shares a file under, and the path the entry
/// names it by (relative to the song's folder). Background images and
/// movies go under `bg/`, scripted backgrounds' files under `bga/`, a
/// work's layers under `layer/`, the rest as named. A desktop reading a
/// share writes each at its named path; one making a share reads each
/// there.
pub fn stored_files(entry: &ManifestEntry) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let mut push = |stored: String, named: String| {
        if !named.is_empty() && !out.iter().any(|(s, _)| *s == stored) {
            out.push((stored, named));
        }
    };
    let plain = |p: &str| (p.to_string(), p.to_string());
    let (s, n) = plain(entry.chart.as_str());
    push(s, n);
    let (s, n) = plain(entry.music.as_str());
    push(s, n);
    for c in &entry.charts {
        if let Some(m) = &c.music {
            let (s, n) = plain(m.as_str());
            push(s, n);
        }
    }
    for f in [
        &entry.banner,
        &entry.background,
        &entry.jacket,
        &entry.cd_title,
        &entry.lyrics,
        &entry.preview,
    ]
    .into_iter()
    .flatten()
    {
        let (s, n) = plain(f.as_str());
        push(s, n);
    }
    for f in &entry.bg_images {
        push(format!("bg/{f}"), f.to_string());
    }
    for v in entry.bg_videos.iter().filter(|v| v.stored) {
        push(format!("bg/{}", v.name), v.name.to_string());
    }
    if let Some(v) = entry.preview_video.as_ref().filter(|v| v.stored) {
        push(format!("bg/{}", v.name), v.name.to_string());
    }
    for f in &entry.bg_scripts {
        push(format!("bga/{f}"), f.to_string());
    }
    for f in &entry.layer_images {
        push(format!("layer/{f}"), f.to_string());
    }
    out
}

/// The segment a share keeps in place of `..`: a file of the song that
/// sits above its folder (a pack's banner or music, `#BANNER:../bn.png`,
/// as a library read in place names it) is kept under a path inside the
/// share ([`valid_path`] refuses `..`), `../bn.png` as `__up__/bn.png`.
pub const UP: &str = "__up__";

/// The path a share lists and serves stored path `stored` (of
/// [`stored_files`]) under: each `..` segment as [`UP`]; every other path
/// as it is. The uploader lists and puts each file at it; a reader asks
/// for each file the entry names at it.
pub fn share_path(stored: &str) -> String {
    if !stored.split('/').any(|p| p == "..") {
        return stored.to_string();
    }
    stored
        .split('/')
        .map(|p| if p == ".." { UP } else { p })
        .collect::<Vec<_>>()
        .join("/")
}

/// `path` (a [`share_path`]) as a share may list it, else
/// [`ShareError::BadPath`]: checked before an upload, so that a path the
/// server would refuse the whole share for is said as what it is.
pub fn check_path(path: &str) -> Result<(), ShareError> {
    if valid_path(path) {
        Ok(())
    } else {
        Err(ShareError::BadPath(path.to_string()))
    }
}

/// The files a play needs first, of [`stored_files`]: the chart, the
/// music, the pictures and the lyrics (everything but what the
/// background changes play, which a play fetches when it comes).
pub fn is_small(stored: &str) -> bool {
    !(stored.starts_with("bg/") || stored.starts_with("bga/") || stored.starts_with("layer/"))
}

/// The bytes [`is_small`]'s files of `files` take, as their list says
/// (a size the list gives below zero counted as none).
pub fn small_bytes<'a>(files: impl IntoIterator<Item = &'a ShareFileDoc>) -> u64 {
    files
        .into_iter()
        .filter(|f| is_small(&f.path))
        .map(|f| f.bytes.max(0.0) as u64)
        .sum()
}

/// Where song `n` of share `share` (served at `base`) has listed file
/// `f`: the address its list gives, else the share's own file route.
pub fn listed_url(base: &str, share: &str, n: usize, f: &ShareFileDoc) -> String {
    if f.url.is_empty() {
        file_url(base, share, n, &f.path)
    } else {
        resolve_url(base, &f.url)
    }
}

/// The share id a `--shared` argument names: a link (`…#/s/<id>`), or
/// the id itself.
pub fn parse_link(arg: &str) -> Option<String> {
    let arg = arg.trim();
    let id = match arg.rsplit_once("#/s/") {
        Some((_, rest)) => rest.split(['?', '&', '/']).next().unwrap_or(""),
        None => arg,
    };
    valid_id(id).then(|| id.to_string())
}

/// The page a share is opened at: the API's base is `api` beside the
/// page, so the link is the base without it, then `#/s/<id>`.
pub fn link_of(base: &str, id: &str) -> String {
    let page = base
        .trim_end_matches('/')
        .strip_suffix("/api")
        .unwrap_or(base.trim_end_matches('/'));
    format!("{page}/#/s/{id}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The gap the review's second pass named first: nothing tied the
    /// record the game writes for a shared song to where the room's
    /// authority reads a chart's digest. A bundled song read as the
    /// library reads every simfile (generated chart versions among its
    /// charts), its entry made, its record written as a share's is: the
    /// digests the authority reads from it (`ddi_share_protocol`'s
    /// `record_chart_digests`, the server's own reading) are every
    /// chart's, each the very string the game makes that chart's key
    /// from (`ddi_ui::state::room::content_id`: the digest's `Display`).
    /// A renamed field, another form of the digest or a generated
    /// version left out of the entry fails here, not as
    /// `digest_mismatch` on every online pick.
    #[test]
    fn a_shared_song_s_record_carries_each_chart_s_digest_where_the_room_reads_it() {
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/songs/into-my-dream/Into My Dream.ssc");
        let text = String::from_utf8_lossy(&std::fs::read(&file).unwrap()).into_owned();
        let song = crate::scan::parse_simfile(&text, "ssc").unwrap();
        let entry = crate::manifest::summarize(
            crate::manifest::EntryMeta {
                id: "bundled:into-my-dream".into(),
                title: "Into My Dream".into(),
                chart: "Into My Dream.ssc".into(),
                music: "music.ogg".into(),
                ..Default::default()
            },
            &song,
        );
        assert!(entry.charts.len() > 4);
        assert!(
            entry.charts.iter().any(|c| c.derivation.is_some()),
            "a generated version among them"
        );
        let record = record_of(&entry, "Pack", 1.0, 2.0);
        // As it travels: JSON text, read back as the server reads it.
        let sent: Value = serde_json::from_str(&record.to_string()).unwrap();
        let read = ddi_share_protocol::record_chart_digests(&sent);
        assert_eq!(read.len(), entry.charts.len(), "one a chart: {read:?}");
        for chart in &entry.charts {
            let key = chart.digest.expect("a digest").to_string();
            assert!(
                read.contains(&key),
                "chart {} ({}) is not in the record as the room's key {key}: {read:?}",
                chart.index,
                chart.layout
            );
        }
        // The room's song list (revision 17): the server's reading of the
        // record's original charts makes the key the game makes of them
        // (`ddi_ui::state::room::song_key`: its original charts' digests).
        let originals = ddi_share_protocol::record_song_charts(&sent);
        assert_eq!(
            originals.len(),
            entry.charts.iter().filter(|c| c.derivation.is_none()).count()
        );
        assert!(originals.iter().all(|c| !c.style.is_empty() && !c.difficulty.is_empty()));
        let key = song_key(originals.iter().map(|c| c.digest.as_str()));
        let digests: Vec<String> = entry
            .charts
            .iter()
            .filter(|c| c.derivation.is_none())
            .map(|c| c.digest.expect("a digest").to_string())
            .collect();
        assert_eq!(key, song_key(digests.iter().map(String::as_str)));
        // And the reader's own way back gives the entry again.
        let (back, pack) = record_entry(&sent).expect("the entry");
        assert_eq!((back, pack.as_str()), (entry, "Pack"));
    }

    /// support-2: a song read in place that names files above its folder
    /// (`#BANNER:../bn.png`, its music and a background change's image in
    /// the pack's folder) is listed under paths a share keeps, each
    /// distinct; the entry's names stay as they are (a reader maps them
    /// with [`share_path`] too); a path no share may keep is said so.
    #[test]
    fn files_above_the_songs_folder_are_shared_under_paths_a_share_keeps() {
        let entry: ManifestEntry = serde_json::from_value(serde_json::json!({
            "id": "a", "title": "A", "artist": "B",
            "chart": "song.sm", "music": "../music.ogg", "banner": "../bn.png",
            "bg_images": ["../x.png", "x.png"], "charts": [],
        }))
        .unwrap();
        let files = stored_files(&entry);
        // As stored, a share could keep none of them (the server refused
        // the whole share, read as "too large").
        assert!(!valid_path(&files[1].0) && !valid_path(&files[3].0));
        let listed: Vec<String> = files.iter().map(|(s, _)| share_path(s)).collect();
        assert_eq!(
            listed,
            ["song.sm", "__up__/music.ogg", "__up__/bn.png", "bg/__up__/x.png", "bg/x.png"]
        );
        assert!(listed.iter().all(|p| check_path(p).is_ok() && valid_path(p)));
        let named: Vec<&str> = files.iter().map(|(_, n)| n.as_str()).collect();
        assert_eq!(named, ["song.sm", "../music.ogg", "../bn.png", "../x.png", "x.png"]);
        assert_eq!(share_path("bg/a b.png"), "bg/a b.png");
        assert_eq!(
            check_path("bg\\x.png"),
            Err(ShareError::BadPath("bg\\x.png".into()))
        );
    }

    #[test]
    fn ids_are_short_and_plain() {
        assert!(valid_id("abc12345") && valid_id("A") && valid_id(&"z".repeat(32)));
        assert!(!valid_id("") && !valid_id("ab-c") && !valid_id(&"z".repeat(33)));
        assert_eq!(song_id("abc12345", 3), "shared:abc12345:3");
        assert_eq!(parse_song_id("shared:abc12345:3"), Some(("abc12345", 3)));
        assert_eq!(parse_song_id("shared:abc12345:x"), None);
        assert_eq!(parse_song_id("shared:ab c:1"), None);
        assert_eq!(parse_song_id("u-abc"), None);
        assert!(is_shared_id("shared:q:0") && !is_shared_id("beatucada"));
    }

    #[test]
    fn the_time_left_reads_plainly() {
        let at = Some(1_900_000_000.0);
        assert_eq!(
            expires_in(at, 1_900_000_000.0 - 90.0).as_deref(),
            Some("expires in 2 min")
        );
        assert_eq!(
            expires_in(at, 1_900_000_000.0 - 7200.0).as_deref(),
            Some("expires in 2 h")
        );
        assert_eq!(
            expires_in(at, 1_900_000_000.0 - 3.0 * 86_400.0).as_deref(),
            Some("expires in 3 days")
        );
        assert_eq!(expires_in(at, 1_900_000_001.0).as_deref(), Some("expired"));
        assert_eq!(expires_in(None, 0.0), None);
    }

    #[test]
    fn a_shares_files_are_stored_as_the_web_keeps_them() {
        let entry: ManifestEntry = serde_json::from_value(serde_json::json!({
            "id": "u-1", "title": "T", "artist": "A", "chart": "song.ssc", "music": "song.ogg",
            "banner": "bn.png", "bg_images": ["BG/one.png"],
            "bg_videos": [{"name": "clip.avi", "format": {"container": "avi", "codec": "h264"}},
                          {"name": "gone.avi", "format": {"container": "avi", "codec": "h264"}, "stored": false}],
            "bg_scripts": ["Fx/default.lua"], "layer_images": ["back.png"]
        }))
        .unwrap();
        let files = stored_files(&entry);
        assert_eq!(
            files,
            vec![
                ("song.ssc".to_string(), "song.ssc".to_string()),
                ("song.ogg".to_string(), "song.ogg".to_string()),
                ("bn.png".to_string(), "bn.png".to_string()),
                ("bg/BG/one.png".to_string(), "BG/one.png".to_string()),
                ("bg/clip.avi".to_string(), "clip.avi".to_string()),
                (
                    "bga/Fx/default.lua".to_string(),
                    "Fx/default.lua".to_string()
                ),
                ("layer/back.png".to_string(), "back.png".to_string()),
            ]
        );
        assert!(is_small("song.ogg") && !is_small("bg/clip.avi"));
        let record = record_of(&entry, "P", 1.0, 2.0);
        let (back, pack) = record_entry(&record).unwrap();
        assert_eq!(back.id, "u-1");
        assert_eq!(pack, "P");
        let doc: ShareDoc = serde_json::from_str(
            r#"{"pack":"P","expires_at":null,"songs":[{"record":{"entry":{"id":"u-1","title":"T","artist":"A","chart":"a.ssc","music":"a.ogg"}},"files":[{"path":"a.ssc","bytes":3,"url":"s/x/f/0/a.ssc"}]}],"pack_art":null}"#,
        )
        .unwrap();
        assert_eq!(doc.songs[0].files[0].url, "s/x/f/0/a.ssc");
        // Absent fields stay absent in what is sent.
        let new = NewShare {
            pack: "P".into(),
            expires: "1w".into(),
            songs: vec![ShareSongDoc {
                record: serde_json::json!({"pack": "P"}),
                files: vec![ShareFileDoc {
                    path: "a.ssc".into(),
                    bytes: 3.0,
                    url: String::new(),
                }],
            }],
            pack_art: false,
        };
        assert_eq!(
            serde_json::to_string(&new).unwrap(),
            r#"{"pack":"P","expires":"1w","songs":[{"record":{"pack":"P"},"files":[{"path":"a.ssc","bytes":3.0}]}],"pack_art":false}"#
        );
        assert_eq!(gone_of(410), Some(ShareError::Gone { expired: true }));
        assert_eq!(gone_of(500), None);
        assert_eq!(
            resolve_url("https://w/app/api", &doc.songs[0].files[0].url),
            "https://w/app/api/s/x/f/0/a.ssc"
        );
        assert_eq!(
            file_url("https://w/app/api/", "abc12345", 1, "bg/a b.png"),
            "https://w/app/api/s/abc12345/f/1/bg/a%20b.png"
        );
    }

    #[test]
    fn a_grant_s_refusals_keep_their_code() {
        let expired = grant_refusal(401, Some("grant_expired"));
        assert!(grant_expired(&expired));
        assert!(grant_expired(&ShareError::of("song.ogg", expired)));
        assert_eq!(
            grant_refusal(403, Some("grant_scope")),
            ShareError::Status {
                status: 403,
                body: Some("grant_scope".into())
            }
        );
        assert_eq!(
            grant_refusal(401, Some("unauthorized")),
            ShareError::TokenRefused
        );
        assert!(!grant_expired(&ShareError::TokenRefused));
        // A second share under one grant (2026-11-15), and a room's
        // shares full, keep their codes.
        assert_eq!(
            grant_refusal(409, Some("grant_used")),
            ShareError::Status {
                status: 409,
                body: Some("grant_used".into())
            }
        );
        assert_eq!(
            grant_refusal(413, Some("grant_limits")),
            ShareError::Status {
                status: 413,
                body: Some("grant_limits".into())
            }
        );
    }

    /// Forever asked with an uploader's token (2026-11-26): its own
    /// refusal, not the token refused; any other `400` as it came.
    #[test]
    fn forever_is_refused_by_its_own_code() {
        assert_eq!(
            refusal(400, Some("expiry_admin_only\n")),
            ShareError::ForeverAdminOnly
        );
        assert_eq!(
            refusal(400, Some("bad request: x")),
            ShareError::Status {
                status: 400,
                body: Some("bad request: x".into())
            }
        );
        assert!(ShareError::ForeverAdminOnly.to_string().contains("1 month"));
    }

    #[test]
    fn links_name_their_share() {
        assert_eq!(
            parse_link("https://sugoijan.dev/ditoditoinfinito/#/s/abc12345"),
            Some("abc12345".into())
        );
        assert_eq!(parse_link("abc12345"), Some("abc12345".into()));
        assert_eq!(
            parse_link("http://x/#/s/abc12345?x=1"),
            Some("abc12345".into())
        );
        assert_eq!(parse_link("not a link!"), None);
        assert_eq!(
            link_of("https://sugoijan.dev/ditoditoinfinito/api", "abc12345"),
            "https://sugoijan.dev/ditoditoinfinito/#/s/abc12345"
        );
        assert_eq!(
            link_of("http://127.0.0.1:8787/x", "abc12345"),
            "http://127.0.0.1:8787/x/#/s/abc12345"
        );
    }
}
