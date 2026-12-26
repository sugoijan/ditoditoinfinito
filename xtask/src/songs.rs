//! `gen-songs`: scan `assets/songs/<id>/` and emit `target/songs/index.json`,
//! the manifest the app fetches at runtime, and the bundled charts' list
//! compiled into the game (`ddi_library::bundled_charts`, committed). Each
//! song directory must contain a simfile (`.ssc`, `.sm` or `.dwi`, preferred
//! in that order, as for imported songs) and a `PROVENANCE.toml` naming the
//! audio file.

use ddi_library::path::RelPath;

use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};
use ddi_library::bundled_charts;
use ddi_library::manifest::{EntryMeta, Manifest, summarize};
use serde::Deserialize;

use crate::repo_root;

/// `assets/songs/<id>/PROVENANCE.toml`. A key it does not know is refused,
/// as the noteskins' and the announcers' are (a key written under a
/// table's header by mistake would otherwise vanish).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Provenance {
    pub(crate) title: String,
    pub(crate) artist: String,
    /// Audio file name inside the directory.
    pub(crate) music: String,
    #[serde(default)]
    pub(crate) banner: Option<String>,
    #[serde(default)]
    pub(crate) background: Option<String>,
    /// One-line credit for the song list, e.g. "Sevish · CC BY 4.0".
    #[serde(default)]
    pub(crate) credit: String,
    pub(crate) source: Source,
    #[serde(default)]
    pub(crate) licenses: Vec<LicenseEntry>,
    #[serde(default)]
    pub(crate) excluded: Vec<String>,
    #[serde(default)]
    pub(crate) modifications: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Source {
    pub(crate) url: String,
    #[serde(default)]
    pub(crate) commit: String,
    #[serde(default)]
    pub(crate) path: String,
    #[serde(default)]
    pub(crate) retrieved: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LicenseEntry {
    /// `music`, `charts`, `graphics` or a file name.
    pub(crate) part: String,
    pub(crate) spdx: String,
    pub(crate) holders: Vec<String>,
    /// The licence's own text or page (StepMania's `Licenses.txt` for its
    /// licence); where empty, the SPDX licence's page. Never a page that
    /// only says which licence applies: that is `declared`.
    #[serde(default)]
    pub(crate) url: String,
    /// The page where the work's source declares this part's licence,
    /// where that is not the licence itself (OutFox Serenity's
    /// guidelines for its charts); shown beside the licence's own link.
    #[serde(default)]
    pub(crate) declared: String,
}

pub(crate) fn scan(root: &Path) -> Result<Vec<(String, Provenance, String)>> {
    let mut out = Vec::new();
    for (id, path) in bundled_charts::folders(root)? {
        let prov_path = path.join("PROVENANCE.toml");
        let prov: Provenance = toml::from_str(
            &fs::read_to_string(&prov_path)
                .with_context(|| format!("reading {}", prov_path.display()))?,
        )
        .with_context(|| format!("parsing {}", prov_path.display()))?;
        // Same choice as for imported songs (.ssc over .sm over .dwi).
        let chart = bundled_charts::simfile(&path)?
            .ok_or_else(|| anyhow::anyhow!("{id}: no .ssc/.sm/.dwi chart file"))?;
        if !RelPath::new(&prov.music)
            .to_path(&path)
            .is_some_and(|p| p.is_file())
        {
            bail!("{id}: music file `{}` missing", prov.music);
        }
        for f in [&prov.banner, &prov.background].into_iter().flatten() {
            if !RelPath::new(f).to_path(&path).is_some_and(|p| p.is_file()) {
                bail!("{id}: graphic `{f}` missing");
            }
        }
        out.push((id, prov, chart));
    }
    Ok(out)
}

/// What a bundled movie is ([`ddi_library::video::sniff`], with the MP4
/// index read where the head points to it).
fn sniff_file(path: &Path) -> Result<ddi_platform::video::VideoFormat> {
    use ddi_library::video::{MP4_INDEX_LEN, SNIFF_LEN, mp4_index_at, mp4_index_codec, sniff};
    use std::io::{Read, Seek, SeekFrom};
    let mut file = fs::File::open(path)?;
    let mut head = Vec::new();
    (&mut file).take(SNIFF_LEN as u64).read_to_end(&mut head)?;
    let mut format = sniff(&head);
    if let Some(at) = mp4_index_at(&head) {
        let mut index = Vec::new();
        file.seek(SeekFrom::Start(at))?;
        file.take(MP4_INDEX_LEN as u64).read_to_end(&mut index)?;
        format.codec = mp4_index_codec(&index);
    }
    Ok(format)
}

/// Whether this run is CI's: `CI` set and not empty (review 7: there the
/// committed bundled charts' list is checked, never rewritten).
fn on_ci(var: Option<std::ffi::OsString>) -> bool {
    var.is_some_and(|v| !v.is_empty())
}

/// The bundled charts' list `fresh` against the committed one at `path`,
/// whatever line endings the checkout gave it (a Windows checkout's may be
/// CRLF; `bundled_charts` reads lines either way): written where it
/// differs; refused stale with `--check`, and on CI (`ci`), where every
/// runner rewrote it before compiling, so a commit that forgot it passed
/// unseen. Whether it was written.
fn bundled_list(path: &Path, fresh: &str, check: bool, ci: bool) -> Result<bool> {
    let same = fs::read_to_string(path).is_ok_and(|c| c.replace("\r\n", "\n") == fresh);
    if same {
        return Ok(false);
    }
    if check || ci {
        bail!(
            "{} is stale; run `{}` and commit it",
            bundled_charts::PATH,
            bundled_charts::REGENERATE
        );
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(path, fresh).with_context(|| format!("writing {}", path.display()))?;
    Ok(true)
}

/// Chart `index` of `song` as the workers estimate an imported song's
/// (`ddi_rating::estimate_for_song_select`, the one entry point of both,
/// so that a bundled chart and an imported copy of it say the same), read
/// as the game keeps it: the estimator's JSON through
/// `ChartEstimate::from_rating_json`. None where it answers none.
fn estimate(song: &ddi_chart::Song, index: usize) -> Option<ddi_library::manifest::ChartEstimate> {
    let e = ddi_rating::estimate_for_song_select(song, index).ok()?;
    ddi_library::manifest::ChartEstimate::from_rating_json(&serde_json::to_string(&e).ok()?)
}

/// The bundled songs under `root`: the manifest, and each song read, in
/// its order.
fn manifest(root: &Path) -> Result<(Manifest, Vec<(String, ddi_chart::Song)>)> {
    let songs = scan(root)?;
    let mut entries = Vec::new();
    let mut parsed = Vec::new();
    for (id, p, chart) in &songs {
        let song_dir = root.join("assets/songs").join(id);
        let song = bundled_charts::read_song(id, &song_dir, chart).map_err(anyhow::Error::msg)?;
        let files: Vec<String> = fs::read_dir(&song_dir)?
            .filter_map(|e| e.ok())
            .map(|e| format!("{id}/{}", e.file_name().to_string_lossy()))
            .collect();
        let index = ddi_library::pack::PathIndex::new(&files);
        let background = p.background.as_ref().map(|b| format!("{id}/{b}"));
        let bg_images = ddi_library::backgrounds::referenced_images(
            &song,
            RelPath::new(id),
            &index,
            background.as_deref().map(RelPath::new),
        )
        .into_iter()
        .map(|(relative, _)| relative)
        .collect();
        let bg_videos =
            ddi_library::backgrounds::referenced_movies(&song, RelPath::new(id), &index)
                .into_iter()
                .map(|(name, _)| {
                    Ok(ddi_library::manifest::VideoRef {
                        format: sniff_file(
                            &name
                                .to_path(&song_dir)
                                .ok_or_else(|| anyhow::anyhow!("invalid movie path: {name}"))?,
                        )?,
                        name,
                        stored: true,
                    })
                })
                .collect::<Result<_>>()?;
        let mut entry = summarize(
            EntryMeta {
                id: id.clone(),
                title: p.title.clone(),
                artist: p.artist.clone(),
                chart: chart.clone().into(),
                music: p.music.clone().into(),
                banner: p.banner.clone().map(Into::into),
                background: p.background.clone().map(Into::into),
                bg_images,
                bg_videos,
                // Bundled songs have no shared folders.
                bg_shared: Vec::new(),
                credit: p.credit.clone(),
            },
            &song,
        );
        // Their MSD and their DDI estimate, for the option that shows them
        // (plan `msd-ratings`): the estimate for original Single charts.
        for c in &mut entry.charts {
            c.msd = song
                .charts
                .get(c.index)
                .and_then(|chart| ddi_msd::chart::chart_msd(&song, chart))
                .map(|v| v.map(|x| (x * 100.0).round() / 100.0));
            c.estimate = (c.layout == "dance-single" && c.derivation.is_none())
                .then(|| estimate(&song, c.index))
                .flatten();
        }
        entries.push(entry);
        parsed.push((id.clone(), song));
    }
    Ok((Manifest { songs: entries }, parsed))
}

pub(crate) fn gen_songs(check: bool) -> Result<()> {
    let ci = on_ci(std::env::var_os("CI"));
    let root = repo_root();
    let (manifest, parsed) = manifest(&root)?;
    // The charts as shipped, compiled into the game: written beside the
    // manifest, from the same reading.
    let catalog = bundled_charts::write(parsed.iter().map(|(id, song)| (id.as_str(), song)))
        .map_err(|e| anyhow::anyhow!("{}: {e}", bundled_charts::PATH))?;
    let catalog_path = root.join(bundled_charts::PATH);
    if bundled_list(&catalog_path, &catalog, check, ci)? {
        println!("wrote {}", bundled_charts::PATH);
    }
    let json = serde_json::to_string_pretty(&manifest)? + "\n";
    let out = root.join("target/songs/index.json");
    let name = out.display().to_string();
    if crate::generated(&out, &json, check, &name, "gen-songs")? {
        println!("wrote {name} ({} songs)", manifest.songs.len());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bundled index's estimates are what the rating workers would say
    /// of the same charts (`crates/msd-worker`, `ddi_ui::state::ratings`:
    /// the song select entry point's JSON), chart by chart, so that the two
    /// cannot part again; and it has one for no chart they are not asked of.
    #[test]
    fn the_bundled_index_says_what_the_workers_would() {
        let (manifest, songs) = manifest(&repo_root()).unwrap();
        assert_eq!(manifest.songs.len(), songs.len());
        let mut estimated = 0;
        for (entry, (id, song)) in manifest.songs.iter().zip(&songs) {
            assert_eq!(entry.id, *id);
            for c in &entry.charts {
                let worker = ddi_rating::estimate_for_song_select(song, c.index)
                    .ok()
                    .map(|e| serde_json::to_string(&e).unwrap())
                    .and_then(|json| ddi_library::manifest::ChartEstimate::from_rating_json(&json));
                assert_eq!(c.estimate, worker, "{id} {}", c.index);
                estimated += usize::from(worker.is_some());
            }
        }
        assert!(estimated >= 19, "{estimated}");
        // The one short chart (38 heads): its number and its radar, as an
        // imported copy's.
        let short = manifest.songs.iter().find(|s| s.id == "beatucada");
        let short = short.unwrap().charts.iter().find(|c| c.index == 1);
        let short = short.unwrap().estimate.as_ref().unwrap();
        assert!(short.scalar && short.profile.is_some(), "{short:?}");
        assert_eq!(short.decimal, 1.0);
    }

    /// Review 7: the bundled charts' list is rewritten where it differs,
    /// except on CI and with `--check`, which refuse a stale one, naming
    /// the command; a checkout's CRLF line endings are no difference.
    #[test]
    fn a_stale_bundled_list_fails_on_ci_and_is_written_elsewhere() {
        let dir = std::env::temp_dir().join(format!("ddi-gen-songs-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("bundled_charts.tsv");
        let fresh = "a\tdance-single\t1\nb\tdance-single\t2\n";
        // On CI (`CI` set and not empty): stale refused, the file kept.
        assert!(on_ci(Some("true".into())) && on_ci(Some("1".into())));
        assert!(!on_ci(None) && !on_ci(Some("".into())));
        fs::write(&path, "a\tdance-single\t1\n").unwrap();
        let e = bundled_list(&path, fresh, false, true)
            .unwrap_err()
            .to_string();
        assert!(e.contains("cargo run -p xtask -- gen-songs"), "{e}");
        assert!(e.contains(bundled_charts::PATH), "{e}");
        assert_eq!(fs::read_to_string(&path).unwrap(), "a\tdance-single\t1\n");
        assert!(bundled_list(&path, fresh, true, false).is_err(), "--check");
        // Missing on CI: stale too.
        assert!(bundled_list(&dir.join("none.tsv"), fresh, false, true).is_err());
        // Elsewhere: written, then the same.
        assert!(bundled_list(&path, fresh, false, false).unwrap());
        assert_eq!(fs::read_to_string(&path).unwrap(), fresh);
        assert!(!bundled_list(&path, fresh, false, false).unwrap());
        assert!(!bundled_list(&path, fresh, false, true).unwrap());
        // A CRLF checkout of the same list: fresh everywhere, not rewritten.
        let crlf = fresh.replace('\n', "\r\n");
        fs::write(&path, &crlf).unwrap();
        for (check, ci) in [(false, true), (true, false), (false, false)] {
            assert!(
                !bundled_list(&path, fresh, check, ci).unwrap(),
                "{check} {ci}"
            );
        }
        assert_eq!(fs::read_to_string(&path).unwrap(), crlf);
        let _ = fs::remove_dir_all(&dir);
    }
}
