//! `gen-credits`: the attribution the game must ship (CC-BY §3(a)).
//!
//! Reads every `assets/songs/<id>/PROVENANCE.toml`, the chart files (for
//! per-chart `#CREDIT` authors of playable charts), the bundled noteskins'
//! `assets/noteskins/<game>/<name>/PROVENANCE.toml`, our announcers'
//! `assets/announcers/<name>/<language>/PROVENANCE.toml`,
//! `assets/fonts/PROVENANCE.toml` (and each font's copyright, its `name`
//! record 0), `assets/title/PROVENANCE.toml` (the title's font, Dosis),
//! `video/FFMPEG.toml` (the video decoder, LGPL), `THIRD_PARTY.toml`
//! (code from other projects, with their notices) and the Rust crates
//! (`rust_credits`), then writes `credits/CREDITS.md` and
//! `credits/THIRD_PARTY_RUST.md` (checked in; CI verifies they are fresh)
//! and `target/credits/credits.json` (the web's, served and shown on the
//! Credits screen) and `credits-desktop.json` (the desktop's). It does
//! not read `REUSE.toml`, which annotates the same files and is kept in
//! step with these records by hand (`reuse lint` checks its side).
//!
//! Since round CR1 (2026-12-12) it also reads `credits/people.toml` and
//! `credits/tools.toml` (and since round CR1d `credits/thanks.toml`) and
//! writes the roll's lines into the JSON
//! ([`roll`]), and credits Rust's standard library from the installed
//! toolchain's own notices.

mod roll;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};
use ddi_chart::formats::sm::parse_simfile;
use ddi_library::credits::{
    AnnouncerCredit, ChartCredit, CodeCredit, ComponentCredit, FontCredit, LicenseLink, PartCredit,
    Roll, SkinCredit, SongCredit, StdCredit, TrainedOnCredit, VideoCredit,
};
use serde::Serialize;

use crate::{noteskins, songs};

use crate::repo_root;

#[derive(Debug, Serialize)]
struct CreditsJson {
    songs: Vec<SongCredit>,
    noteskins: Vec<SkinCredit>,
    announcers: Vec<AnnouncerCredit>,
    fonts: Vec<FontCredit>,
    video: VideoCredit,
    /// One build's of [`Self::code_all`] ([`Self::for_platform`]).
    code: Vec<CodeCredit>,
    /// Every entry of `THIRD_PARTY.toml`, with the builds it is in (its
    /// `platforms`; empty: both): each build's file leaves out the
    /// others' alone (the importer's fonts are the desktop's).
    #[serde(skip)]
    code_all: InBuilds<CodeCredit>,
    /// What is linked with FFmpeg, with the builds it is in: the web's
    /// module has wasi-sdk's libc and builtins, the desktop's helper
    /// neither.
    #[serde(skip)]
    components_all: InBuilds<ComponentCredit>,
    /// The Rust libraries in the web build and the desktop binary, with
    /// their licences' notices (`rust_credits`; THIRD_PARTY_RUST.md).
    #[serde(skip)]
    rust_all: crate::rust_credits::RustCredits,
    /// One build's of them: the web's in `credits.json`, the desktop's in
    /// `credits-desktop.json`.
    rust: Option<crate::rust_credits::Section>,
    /// Rust's standard library, as the toolchain ships its notices.
    rust_std: Option<StdCredit>,
    /// What the Credits screen's roll shows: one build's
    /// ([`Self::for_platform`]).
    roll: Roll,
    /// The key of this build's compiled-in roll ([`CompiledRoll`]): the
    /// game takes this file's details only where it matches its own.
    roll_key: String,
    /// Every bundled skin, ours too: the makers' works.
    #[serde(skip)]
    all_skins: Vec<SkinCredit>,
    #[serde(skip)]
    people: roll::People,
    #[serde(skip)]
    tools: roll::Tools,
    /// "Special thanks" (`credits/thanks.toml`), the same in every build.
    #[serde(skip)]
    thanks: Vec<ddi_library::credits::ThanksGroup>,
    /// `LICENSES/MIT.txt`.
    #[serde(skip)]
    mit: String,
    /// Every entry of `THIRD_PARTY.toml`, each build's.
    #[serde(skip)]
    code_flat: Vec<CodeCredit>,
    /// The published site (`site/seo/metadata.toml`), for CREDITS.md's links to
    /// files the site serves; the Credits screen links them relatively.
    #[serde(skip)]
    site_url: String,
}

#[derive(serde::Deserialize)]
struct SiteMetadata {
    canonical_url: String,
}

#[derive(serde::Deserialize)]
struct ThirdParty {
    #[serde(default)]
    code: Vec<ThirdPartyCode>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ThirdPartyCode {
    name: String,
    what: String,
    files: Vec<String>,
    spdx: String,
    holders: Vec<String>,
    source: String,
    /// The upstream Git commit (hexadecimal); empty where there is none (a
    /// brand's file from its owner's package, round TL), and then not
    /// said.
    #[serde(default)]
    commit: String,
    /// The version taken where it is not a Git commit (a release's name).
    #[serde(default)]
    version: String,
    /// The licence's page; for an expression of several licences, one of
    /// theirs (each gets its own link, [`license_links`]).
    license_url: String,
    /// A file holding the notice; for MIT it may be omitted (the notice is
    /// `LICENSES/MIT.txt` with the holders' copyright line).
    #[serde(default)]
    notice: Option<String>,
    /// The builds it is in, `web` and `desktop`; empty: both.
    #[serde(default)]
    platforms: Vec<String>,
    /// What it is ([`roll::has_tier`]).
    kind: String,
    /// The roll's line it is named on.
    group: String,
    /// The name that line shows for it.
    #[serde(default)]
    project: String,
    /// A mark's trademark line, as its `what` writes it.
    #[serde(default)]
    trademark: String,
}

/// The builds a credits file is for ([`CreditsJson::for_platform`]).
const PLATFORMS: [&str; 2] = ["web", "desktop"];

fn check_platforms(what: &str, platforms: &[String]) -> Result<()> {
    for p in platforms {
        if !PLATFORMS.contains(&p.as_str()) {
            bail!("{what}: platforms holds {p:?}; only \"web\" and \"desktop\"");
        }
    }
    Ok(())
}

/// Whether an entry for `platforms` (empty: every build) is in `platform`'s.
fn in_build(platforms: &[String], platform: &str) -> bool {
    platforms.is_empty() || platforms.iter().any(|p| p == platform)
}

/// A Git commit as the records write one: 7 to 40 hexadecimal digits.
fn is_commit(text: &str) -> bool {
    (7..=40).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_hexdigit())
}

/// A link for each licence of an expression of several (`A AND B`, `A OR
/// B`): its name and its page; none for a single licence, whose link is
/// the entry's own. `url`, the entry's link, must be one of theirs.
fn license_links(what: &str, spdx: &str, url: &str) -> Result<Vec<LicenseLink>> {
    if spdx.contains('(') || spdx.contains(')') {
        bail!("{what}: {spdx:?}: an expression with parentheses is not read here");
    }
    let ids: Vec<&str> = spdx
        .split(" AND ")
        .flat_map(|s| s.split(" OR "))
        .map(str::trim)
        .collect();
    if ids.len() < 2 {
        return Ok(Vec::new());
    }
    let mut links = Vec::new();
    for id in ids {
        let link = license_url(id);
        if link.is_empty() {
            bail!("{what}: no page known for {id}, one of {spdx:?}");
        }
        links.push(LicenseLink {
            name: license_name(id),
            spdx: id.to_string(),
            url: link,
        });
    }
    if !links.iter().any(|l| l.url == url) {
        bail!("{what}: license_url {url:?} is none of {spdx:?}'s pages");
    }
    Ok(links)
}

fn code_credits(root: &Path) -> Result<InBuilds<CodeCredit>> {
    let path = root.join("credits/THIRD_PARTY.toml");
    let tp: ThirdParty =
        toml::from_str(&fs::read_to_string(&path)?).context("parsing THIRD_PARTY.toml")?;
    let mut out = Vec::new();
    for c in tp.code {
        let what = format!("THIRD_PARTY.toml: {}", c.name);
        check_platforms(&what, &c.platforms)?;
        roll::check_entry(&what, &c.kind, &c.group, &c.trademark)?;
        if !c.commit.is_empty() && !is_commit(&c.commit) {
            bail!(
                "{what}: commit {:?} is no Git commit; a version that is not one goes in `version`",
                c.commit
            );
        }
        let licenses = license_links(&what, &c.spdx, &c.license_url)?;
        for f in &c.files {
            // A folder (named with its `/`) where every file of it is the
            // entry's, or a file name with `*` in it where every file of
            // its folder it matches is (Noto's emoji and its flags,
            // hundreds of images each): at least one must be there.
            let there = match f.strip_suffix('/') {
                Some(dir) => root.join(dir).is_dir(),
                None if f.contains('*') => matches_any(&root.join(f))?,
                None => root.join(f).is_file(),
            };
            if !there {
                bail!("THIRD_PARTY.toml: {}: {f} does not exist", c.name);
            }
        }
        let notice = match (&c.notice, c.spdx.as_str()) {
            (Some(file), _) => fs::read_to_string(root.join(file))
                .with_context(|| format!("THIRD_PARTY.toml: {}: reading {file}", c.name))?,
            (None, "MIT") => {
                let template = fs::read_to_string(root.join("LICENSES/MIT.txt"))?;
                if !template.contains(MIT_HOLDERS) {
                    bail!("LICENSES/MIT.txt: no copyright line to fill in");
                }
                fill_mit(&template, &c.holders)
            }
            (None, other) => bail!(
                "THIRD_PARTY.toml: {}: a {other} entry needs a notice file",
                c.name
            ),
        };
        let credit = CodeCredit {
            obliged: ddi_library::credits::obliged(&c.spdx),
            kind: c.kind,
            group: c.group,
            project: c.project,
            trademark: c.trademark,
            name: c.name,
            what: c.what,
            files: c.files,
            license: license_name(&c.spdx),
            spdx: c.spdx,
            holders: c.holders,
            source: c.source,
            commit: c.commit,
            license_url: c.license_url,
            notice: notice.trim_end().to_string(),
            version: c.version,
            licenses,
        };
        roll::check_obliged(&credit)?;
        out.push((credit, c.platforms));
    }
    Ok(out)
}

/// Whether a file of `pattern`'s folder matches its name, where `*` stands
/// for any run of characters (the folder itself is named plainly).
fn matches_any(pattern: &Path) -> Result<bool> {
    let (Some(dir), Some(name)) = (pattern.parent(), pattern.file_name()) else {
        return Ok(false);
    };
    let name = name.to_string_lossy();
    if !dir.is_dir() {
        return Ok(false);
    }
    for e in fs::read_dir(dir).with_context(|| dir.display().to_string())? {
        let e = e?;
        if e.file_type()?.is_file() && wildcard(&name, &e.file_name().to_string_lossy()) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// `text` matched by `pattern`, `*` any run of characters.
fn wildcard(pattern: &str, text: &str) -> bool {
    let mut parts = pattern.split('*');
    let first = parts.next().unwrap_or("");
    let Some(mut rest) = text.strip_prefix(first) else {
        return false;
    };
    let parts: Vec<&str> = parts.collect();
    let Some((last, middle)) = parts.split_last() else {
        return rest.is_empty();
    };
    for p in middle {
        match rest.find(p) {
            Some(i) => rest = &rest[i + p.len()..],
            None => return false,
        }
    }
    rest.len() >= last.len() && rest.ends_with(last)
}

/// `video/FFMPEG.toml`: the fields the credits name (the build script
/// reads the rest).
#[derive(serde::Deserialize)]
struct FfmpegPin {
    name: String,
    version: String,
    license: String,
    homepage: String,
    source_url: String,
    tarball_url: String,
    tarball_sha256: String,
    zlib_version: String,
    wasi_sdk_version: String,
    wasi_libc_commit: String,
    configure: Vec<String>,
    native_configure: Vec<String>,
    video_decoders: Vec<String>,
}

fn ffmpeg_pin(root: &Path) -> Result<FfmpegPin> {
    toml::from_str(&fs::read_to_string(root.join("video/FFMPEG.toml"))?)
        .context("parsing video/FFMPEG.toml")
}

/// The file name of FFmpeg's release tarball, which `stage-video` serves
/// next to the module.
pub fn ffmpeg_tarball(root: &Path) -> Result<String> {
    let pin = ffmpeg_pin(root)?;
    match pin.tarball_url.rsplit('/').next() {
        Some(name) if !name.is_empty() => Ok(name.to_string()),
        _ => bail!("video/FFMPEG.toml: tarball_url has no file name"),
    }
}

/// The web module's licence texts, served next to it (`stage-video`).
const WEB_VIDEO_NOTICES: &str = "video/ddivideo.LICENSE.txt";
/// The desktop helper's notice, beside it in the packages
/// (`tools/package/package.py`).
const DESKTOP_VIDEO_NOTICES: &str = "video/ddi-video-helper.LICENSE.txt";

/// The decoder's credit (the web's notices; [`CreditsJson::for_platform`]
/// sets each build's), and what is linked with FFmpeg with the builds it
/// is in: zlib in both (`video/build.sh`, `video/build-native.sh`),
/// wasi-sdk's libc and builtins in the web's module alone.
/// Each entry with the builds it is in (empty: both).
type InBuilds<T> = Vec<(T, Vec<String>)>;

fn video_credit(root: &Path) -> Result<(VideoCredit, InBuilds<ComponentCredit>)> {
    let tarball = format!("video/{}", ffmpeg_tarball(root)?);
    let pin = ffmpeg_pin(root)?;
    let decoders = format!("--enable-decoder={}", pin.video_decoders.join(","));
    let mut configure = pin.configure;
    configure.push(decoders.clone());
    let mut native_configure = pin.native_configure;
    native_configure.push(decoders);
    let wasi_sdk = pin.wasi_sdk_version;
    let web = vec!["web".to_string()];
    let components = vec![
        (
            ComponentCredit {
                name: format!("zlib {}", pin.zlib_version),
                spdx: "Zlib".into(),
                url: "https://zlib.net/".into(),
                short: "zlib".into(),
            },
            Vec::new(),
        ),
        (
            ComponentCredit {
                name: format!(
                    "wasi-libc from wasi-sdk {wasi_sdk}, with parts from musl (MIT), cloudlibc (BSD-2-Clause) and dlmalloc (public domain)"
                ),
                spdx: "MIT".into(),
                url: format!(
                    "https://github.com/WebAssembly/wasi-libc/tree/{}",
                    pin.wasi_libc_commit
                ),
                short: "wasi-libc".into(),
            },
            web.clone(),
        ),
        (
            ComponentCredit {
                name: format!("LLVM compiler-rt builtins from wasi-sdk {wasi_sdk}"),
                spdx: "Apache-2.0 WITH LLVM-exception".into(),
                url: "https://github.com/WebAssembly/wasi-sdk".into(),
                short: "compiler-rt".into(),
            },
            web,
        ),
    ];
    let video = VideoCredit {
        name: pin.name,
        version: pin.version,
        spdx: pin.license,
        homepage: pin.homepage,
        source_url: pin.source_url,
        tarball_url: pin.tarball_url,
        tarball,
        tarball_sha256: pin.tarball_sha256,
        configure,
        native_configure,
        components: Vec::new(),
        notices: WEB_VIDEO_NOTICES.into(),
    };
    Ok((video, components))
}

/// A font file's copyright notice, its `name` table's record 0 (its
/// Windows English one where it has several).
fn font_copyright(path: &Path) -> Result<String> {
    let data = fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    let face = ttf_parser::Face::parse(&data, 0)
        .map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))?;
    let mut found: Option<String> = None;
    for name in face.names() {
        if name.name_id != ttf_parser::name_id::COPYRIGHT_NOTICE {
            continue;
        }
        let Some(text) = name.to_string() else {
            continue;
        };
        let english =
            name.platform_id == ttf_parser::PlatformId::Windows && name.language_id == 0x409;
        if english || found.is_none() {
            found = Some(text);
        }
        if english {
            break;
        }
    }
    match found {
        Some(text) if !text.trim().is_empty() => Ok(text.trim().to_string()),
        _ => bail!("{}: no copyright notice (name record 0)", path.display()),
    }
}

/// A font file's family, its `name` table's typographic family (16), else
/// its family (1), its Windows English one where it has several.
fn font_family(path: &Path) -> Result<String> {
    let data = fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    let face = ttf_parser::Face::parse(&data, 0)
        .map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))?;
    for id in [
        ttf_parser::name_id::TYPOGRAPHIC_FAMILY,
        ttf_parser::name_id::FAMILY,
    ] {
        let mut found: Option<String> = None;
        for name in face.names() {
            if name.name_id != id {
                continue;
            }
            let Some(text) = name.to_string() else {
                continue;
            };
            let english =
                name.platform_id == ttf_parser::PlatformId::Windows && name.language_id == 0x409;
            if english || found.is_none() {
                found = Some(text);
            }
            if english {
                break;
            }
        }
        if let Some(f) = found.filter(|f| !f.trim().is_empty()) {
            return Ok(f.trim().to_string());
        }
    }
    bail!("{}: no family name (name records 16 and 1)", path.display())
}

/// A licence's text, from `LICENSES/`.
fn license_text(root: &Path, spdx: &str) -> Result<String> {
    let path = root.join("LICENSES").join(format!("{spdx}.txt"));
    Ok(fs::read_to_string(&path)
        .with_context(|| format!("reading LICENSES/{spdx}.txt"))?
        .trim_end()
        .to_string())
}

/// `assets/title/PROVENANCE.toml`: the title's artwork (ours) and the font
/// it is shaped from.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
#[allow(dead_code)]
struct TitleProvenance {
    name: String,
    license: String,
    source: String,
    /// The font's name and its licence's SPDX id: "Dosis ExtraBold (800),
    /// OFL-1.1".
    font: String,
    font_source: String,
    /// The font's notice, relative to the record's folder.
    font_notice: String,
    #[serde(default)]
    modifications: Vec<String>,
}

/// The font the title's lettering is shaped from (the start menu's title,
/// the header's wordmark, the web loader's art): credited as its record
/// says, with the notice it names. No file of it ships.
fn title_font(root: &Path) -> Result<FontCredit> {
    let dir = root.join("assets/title");
    let record = dir.join("PROVENANCE.toml");
    let t: TitleProvenance = toml::from_str(&fs::read_to_string(&record)?)
        .context("parsing assets/title/PROVENANCE.toml")?;
    let Some((font, spdx)) = t.font.rsplit_once(", ") else {
        bail!(
            "assets/title/PROVENANCE.toml: font {:?} names no licence after \", \"",
            t.font
        );
    };
    let link = license_url(spdx);
    if link.is_empty() {
        bail!("assets/title/PROVENANCE.toml: font's licence {spdx:?} is not known");
    }
    let notice_path = dir.join(&t.font_notice);
    let notice = fs::read_to_string(&notice_path)
        .with_context(|| format!("assets/title/PROVENANCE.toml: reading {}", t.font_notice))?;
    let first = notice.lines().next().unwrap_or_default();
    let Some(holders) = first.strip_prefix("Copyright ") else {
        bail!("{}: its first line is no copyright line", t.font_notice);
    };
    Ok(FontCredit {
        // The record names the font with its weight ("Dosis ExtraBold
        // (800)"): its family is its first word's.
        family: font.split(' ').next().unwrap_or(font).to_string(),
        file: font.to_string(),
        spdx: spdx.to_string(),
        holders: holders.trim().to_string(),
        source: t.font_source,
        modified: t.modifications.join(" "),
        license_url: link,
        notice: notice.trim_end().to_string(),
        title: true,
    })
}

fn license_name(spdx: &str) -> String {
    match spdx {
        "CC-BY-3.0" => "CC BY 3.0".into(),
        "CC-BY-4.0" => "CC BY 4.0".into(),
        "CC-BY-SA-3.0" => "CC BY-SA 3.0".into(),
        "CC-BY-SA-4.0" => "CC BY-SA 4.0".into(),
        "CC0-1.0" => "CC0 1.0".into(),
        "OFL-1.1" => "SIL Open Font License 1.1".into(),
        "LGPL-2.1-or-later" => "GNU LGPL 2.1 or later".into(),
        "Zlib" => "zlib licence".into(),
        "MIT" => "MIT".into(),
        "Apache-2.0" => "Apache License 2.0".into(),
        "Unlicense" => "The Unlicense".into(),
        "Apache-2.0 WITH LLVM-exception" => "Apache 2.0 with LLVM Exceptions".into(),
        "LicenseRef-StepMania" => "StepMania's licence (MIT-style)".into(),
        "LicenseRef-PublicDomain" => "Public domain".into(),
        // A brand's mark, used as its owner's guidelines allow: no licence.
        "LicenseRef-Twitch-Brand" => {
            "Twitch's brand guidelines (a trademark, not a licence)".into()
        }
        other => other.into(),
    }
}

fn license_url(spdx: &str) -> String {
    match spdx {
        "CC-BY-3.0" => "https://creativecommons.org/licenses/by/3.0/".into(),
        "CC-BY-4.0" => "https://creativecommons.org/licenses/by/4.0/".into(),
        "CC-BY-SA-3.0" => "https://creativecommons.org/licenses/by-sa/3.0/".into(),
        "CC-BY-SA-4.0" => "https://creativecommons.org/licenses/by-sa/4.0/".into(),
        "CC0-1.0" => "https://creativecommons.org/publicdomain/zero/1.0/".into(),
        "OFL-1.1" => "https://openfontlicense.org/".into(),
        "LGPL-2.1-or-later" => "https://www.gnu.org/licenses/old-licenses/lgpl-2.1.html".into(),
        "Zlib" => "https://zlib.net/zlib_license.html".into(),
        "MIT" => "https://opensource.org/license/mit".into(),
        "Apache-2.0" => "https://www.apache.org/licenses/LICENSE-2.0".into(),
        "Unlicense" => "https://unlicense.org/".into(),
        "Apache-2.0 WITH LLVM-exception" => "https://llvm.org/LICENSE.txt".into(),
        _ => String::new(),
    }
}

fn collect(root: &Path) -> Result<CreditsJson> {
    let mut songs_out = Vec::new();
    for (id, prov, chart_file) in songs::scan(root)? {
        let dir = root.join("assets/songs").join(&id);
        let text = fs::read_to_string(dir.join(&chart_file))
            .with_context(|| format!("reading {chart_file}"))?;
        let ext = chart_file.rsplit('.').next().unwrap_or("sm");
        let song =
            parse_simfile(&text, ext).map_err(|e| anyhow::anyhow!("{id}/{chart_file}: {e}"))?;
        let mut chart_authors: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut charts = Vec::new();
        for chart in song.playable_charts() {
            charts.push(ChartCredit {
                author: chart.credit.trim().to_string(),
                people: Vec::new(),
                layout: chart.layout.to_string(),
                difficulty: chart.difficulty.name().to_string(),
                meter: chart.meter,
            });
            let author = if chart.credit.trim().is_empty() {
                "(uncredited)".to_string()
            } else {
                chart.credit.trim().to_string()
            };
            chart_authors.entry(author).or_default().push(format!(
                "{} {:?} {}",
                chart.layout, chart.difficulty, chart.meter
            ));
        }
        if prov.licenses.is_empty() {
            bail!("{id}: PROVENANCE.toml has no [[licenses]] entries");
        }
        songs_out.push(SongCredit {
            id: id.clone(),
            title: prov.title.clone(),
            artist: prov.artist.clone(),
            source_url: prov.source.url.clone(),
            source_path: prov.source.path.clone(),
            source_commit: prov.source.commit.clone(),
            retrieved: prov.source.retrieved.clone(),
            parts: parts(&format!("assets/songs/{id}"), &prov.licenses)?,
            chart_authors,
            excluded: prov.excluded.clone(),
            modifications: prov.modifications.clone(),
            charts,
        });
    }

    let mut ours = Vec::new();
    let all_skins: Vec<SkinCredit> = noteskins::scan(root)?
        .into_iter()
        .map(|(_, prov, folder)| {
            ours.push(prov.ours);
            Ok(SkinCredit {
                parts: parts(&format!("noteskin {}", folder.name), &prov.licenses)?,
                name: folder.name,
                author: prov.author,
                source_url: prov.source.url,
                source_path: prov.source.path,
                source_commit: prov.source.commit,
                retrieved: prov.source.retrieved,
                excluded: prov.excluded,
                modifications: prov.modifications,
            })
        })
        .collect::<Result<_>>()?;
    let noteskins_out = all_skins
        .iter()
        .zip(&ours)
        .filter(|(_, ours)| !**ours)
        .map(|(k, _)| k.clone())
        .collect();

    // Each voice of each: the built-in's two are one character's.
    let announcers_out = crate::announcers::scan(root)?
        .into_iter()
        .flat_map(|pack| pack.voices.into_iter().map(|(_, prov)| prov))
        .map(|prov| {
            Ok(AnnouncerCredit {
                parts: parts(&format!("announcer {}", prov.name), &prov.licenses)?,
                name: prov.name,
                author: prov.author,
                language: prov.language,
                made_with: prov.made_with,
                model_url: prov.kokoro.model,
                revision: prov.kokoro.revision,
                made: prov.made,
                trained_on: prov
                    .trained_on
                    .into_iter()
                    .map(|t| TrainedOnCredit {
                        license_url: license_url(&t.spdx),
                        voice: t.voice,
                        what: t.what,
                        url: t.url,
                        spdx: t.spdx,
                        holders: t.holders,
                    })
                    .collect(),
            })
        })
        .collect::<Result<_>>()?;

    // Fonts: assets/fonts/PROVENANCE.toml with [[file]] entries, each with
    // its notice (its copyright, then its licence's text: what the OFL
    // asks every copy to carry); then the title's font.
    let mut fonts = Vec::new();
    let font_prov = root.join("assets/fonts/PROVENANCE.toml");
    if font_prov.is_file() {
        #[derive(serde::Deserialize)]
        struct FontProv {
            #[serde(default)]
            file: Vec<FontFile>,
        }
        #[derive(serde::Deserialize)]
        struct FontFile {
            path: String,
            license: String,
            source: String,
            #[serde(default)]
            modified: String,
            #[serde(default)]
            holders: String,
            /// The notice its upstream ships beside it, relative to
            /// `assets/fonts/`, where there is one (Dosis's,
            /// `Dosis-OFL.txt`): carried as it is, so a family cut from
            /// the same file shows one notice. Else its copyright record
            /// and the licence's text.
            #[serde(default)]
            notice: String,
        }
        let fp: FontProv = toml::from_str(&fs::read_to_string(&font_prov)?)
            .context("parsing assets/fonts/PROVENANCE.toml")?;
        for f in fp.file {
            let file = root.join("assets/fonts").join(&f.path);
            let copyright = font_copyright(&file)?;
            let notice = if f.notice.is_empty() {
                let text = license_text(root, &f.license)
                    .with_context(|| format!("assets/fonts/{}", f.path))?;
                format!("{copyright}\n\n{text}")
            } else {
                let n = fs::read_to_string(root.join("assets/fonts").join(&f.notice))
                    .with_context(|| format!("assets/fonts/{}: reading {}", f.path, f.notice))?;
                // The file's own copyright line is the notice's first.
                if !n.starts_with(&copyright) {
                    bail!(
                        "assets/fonts/{}: {} does not start with its copyright, {copyright:?}",
                        f.path,
                        f.notice
                    );
                }
                n.trim_end().to_string()
            };
            fonts.push(FontCredit {
                family: font_family(&file)?,
                license_url: license_url(&f.license),
                notice,
                file: f.path,
                spdx: f.license,
                holders: f.holders,
                source: f.source,
                modified: f.modified,
                title: false,
            });
        }
    }
    fonts.push(title_font(root)?);
    let (video, components_all) = video_credit(root)?;
    let code_all = code_credits(root)?;
    Ok(CreditsJson {
        songs: songs_out,
        noteskins: noteskins_out,
        announcers: announcers_out,
        fonts,
        video,
        code: Vec::new(),
        code_flat: code_all.iter().map(|(c, _)| c.clone()).collect(),
        code_all,
        components_all,
        rust_all: crate::rust_credits::collect(root)?,
        rust: None,
        rust_std: Some(roll::std_credit()?),
        roll: Roll::default(),
        roll_key: String::new(),
        all_skins,
        people: roll::read_people(root)?,
        tools: roll::read_tools(root)?,
        thanks: roll::read_thanks(root)?,
        mit: fs::read_to_string(root.join("LICENSES/MIT.txt"))?,
        site_url: {
            let meta: SiteMetadata =
                toml::from_str(&fs::read_to_string(root.join("site/seo/metadata.toml"))?)
                    .context("parsing site/seo/metadata.toml")?;
            meta.canonical_url
        },
    })
}

fn render_markdown(c: &CreditsJson) -> String {
    let mut md = String::new();
    md.push_str("# Credits\n\n");
    md.push_str("<!-- Generated by `cargo run -p xtask -- gen-credits` from assets/**/PROVENANCE.toml, the fonts' own copyright notices, video/FFMPEG.toml and credits/THIRD_PARTY.toml. Do not edit by hand. -->\n\n");
    md.push_str("Dito Dito Infinito's code is MIT-licensed. The bundled demo songs, noteskins and fonts, the video decoder and the code from other projects below are third-party works used under their own licences; this file and the in-game Credits screen carry the attribution those licences require. Full licence texts are in `LICENSES/`.\n\n");
    md.push_str("## Songs\n\n");
    for s in &c.songs {
        let _ = writeln!(md, "### {} — {}\n", s.title, s.artist);
        let _ = writeln!(
            md,
            "Source: [{}]({}) at commit `{}`, folder `{}` (retrieved {}).\n",
            s.source_url, s.source_url, s.source_commit, s.source_path, s.retrieved
        );
        write_parts(&mut md, &s.parts);
        if !s.chart_authors.is_empty() {
            md.push_str("- **chart authors** (from the simfile's `#CREDIT` tags):\n");
            for (author, charts) in &s.chart_authors {
                let _ = writeln!(md, "  - {}: {}", author, charts.join(", "));
            }
        }
        if !s.excluded.is_empty() {
            let _ = writeln!(md, "- Not included: {}", s.excluded.join("; "));
        }
        if s.modifications.is_empty() {
            md.push_str("- Modifications: none (files are byte-identical to upstream)\n");
        } else {
            let _ = writeln!(md, "- Modifications: {}", s.modifications.join("; "));
        }
        md.push('\n');
    }
    if !c.noteskins.is_empty() {
        md.push_str("## Noteskins\n\n");
        for k in &c.noteskins {
            let _ = writeln!(md, "### {} — {}\n", k.name, k.author);
            let _ = writeln!(
                md,
                "Source: [{}]({}) at commit `{}`, folder `{}` (retrieved {}).\n",
                k.source_url, k.source_url, k.source_commit, k.source_path, k.retrieved
            );
            write_parts(&mut md, &k.parts);
            if !k.excluded.is_empty() {
                let _ = writeln!(md, "- Not included: {}", k.excluded.join("; "));
            }
            if k.modifications.is_empty() {
                md.push_str("- Modifications: none (files are byte-identical to upstream)\n");
            } else {
                let _ = writeln!(md, "- Modifications: {}", k.modifications.join("; "));
            }
            md.push('\n');
        }
    }
    if !c.announcers.is_empty() {
        md.push_str("## Announcers\n\n");
        md.push_str("Our own, made by `tools/announcer-design/kokoro.py` from the pack files beside it; each folder's `PROVENANCE.toml` records what made it.\n\n");
        for a in &c.announcers {
            let _ = writeln!(md, "### {} — {}\n", a.name, a.author);
            let _ = writeln!(
                md,
                "{}. Made with {}: [{}]({}) at revision `{}` (made {}).\n",
                a.language, a.made_with, a.model_url, a.model_url, a.revision, a.made
            );
            write_parts(&mut md, &a.parts);
            for t in &a.trained_on {
                let _ = writeln!(
                    md,
                    "- **What its voice ({}) learned from**: [{}]({}) — {} — [{}]({})",
                    t.voice,
                    t.what,
                    t.url,
                    t.holders.join(", "),
                    license_name(&t.spdx),
                    t.license_url
                );
            }
            md.push('\n');
        }
    }
    if !c.fonts.is_empty() {
        md.push_str("## Fonts\n\n");
        for f in &c.fonts {
            let (name, how) = if f.title {
                (
                    f.file.clone(),
                    "the title's lettering (the start menu, the header's wordmark, the web page's loader) is shaped from it; no file of the font ships"
                        .to_string(),
                )
            } else {
                (
                    format!("`{}`", f.file),
                    if f.modified.is_empty() {
                        String::new()
                    } else {
                        format!("modified: {}", f.modified)
                    },
                )
            };
            let _ = write!(
                md,
                "- {name}: {} — [{}]({}); source: {}",
                f.holders,
                license_name(&f.spdx),
                f.license_url,
                f.source,
            );
            if !how.is_empty() {
                let _ = write!(md, "; {how}");
            }
            if f.title && !f.modified.is_empty() {
                let _ = write!(md, " ({})", f.modified);
            }
            md.push('\n');
        }
        let _ = writeln!(
            md,
            "\nEach font file keeps its copyright notice in its own metadata. The SIL Open Font License's text, `LICENSES/OFL-1.1.txt`, is served beside the web's fonts as [`fonts/OFL-1.1.txt`]({}fonts/OFL-1.1.txt) and ships in the desktop app's `LICENSES/`; the Credits screen shows each font's notice (its copyright and the licence's text).\n",
            c.site_url
        );
    }
    let v = &c.video;
    md.push_str("## Video decoder\n\n");
    let _ = writeln!(
        md,
        "Background videos the browser cannot decode play through a separate module, `video/ddivideo.wasm`, fetched only when a song needs it. It uses code of [{} {}]({}) licensed under the [{}]({}); its source, unmodified, is served next to the module: [`{}`]({}{}) (SHA-256 `{}`; the [release]({}) at FFmpeg, tag: {}). It is built by `video/build.sh` with the configure flags below and linked with `video/ddivideo.c` and `video/packets.c` (this repository's code, MIT); the build script rebuilds it, also against a modified {}.\n",
        v.name,
        v.version,
        v.homepage,
        license_name(&v.spdx),
        license_url(&v.spdx),
        v.tarball,
        c.site_url,
        v.tarball,
        v.tarball_sha256,
        v.tarball_url,
        v.source_url,
        v.name
    );
    md.push_str("Also in the module:\n\n");
    for (p, _) in c
        .components_all
        .iter()
        .filter(|(_, platforms)| in_build(platforms, "web"))
    {
        let _ = writeln!(
            md,
            "- [{}]({}) — [{}]({})",
            p.name,
            p.url,
            license_name(&p.spdx),
            license_url(&p.spdx)
        );
    }
    let _ = writeln!(
        md,
        "\nThe licence texts are served next to the module (`{WEB_VIDEO_NOTICES}`) in builds that include it.\n"
    );
    md.push_str(
        "Configure flags (after the toolchain's `--cc`, `--ar` and the zlib paths):\n\n```\n",
    );
    for flag in &v.configure {
        let _ = writeln!(md, "{flag}");
    }
    md.push_str("```\n");
    let _ = writeln!(
        md,
        "\nOn desktop the same {} release, with zlib, is linked statically into a separate program, `ddi-video-helper` (`video/helper`, MIT), which decodes in a sandboxed process of its own; the game never links FFmpeg. It is built by `video/build-native.sh` with the configure flags below and the desktop's packages ship it with its notice (`{DESKTOP_VIDEO_NOTICES}`), FFmpeg's source and the helper's source, so it can be rebuilt against a modified {} (`cargo build -p ddi-video-helper`).\n",
        v.name, v.name
    );
    md.push_str("Configure flags of the desktop helper's FFmpeg (after `--prefix` and the toolchain's):\n\n```\n");
    for flag in &v.native_configure {
        let _ = writeln!(md, "{flag}");
    }
    md.push_str("```\n");
    if !c.code_all.is_empty() {
        md.push_str("\n## Code from other projects\n\n");
        for (k, platforms) in &c.code_all {
            let _ = writeln!(md, "### {}\n", k.name);
            let at = match (k.commit.is_empty(), k.version.is_empty()) {
                (false, _) => format!(" at commit `{}`", k.commit),
                (true, false) => format!(", version {}", k.version),
                (true, true) => String::new(),
            };
            let license = if k.licenses.is_empty() {
                format!("[{}]({})", k.license, k.license_url)
            } else {
                k.licenses
                    .iter()
                    .map(|l| format!("[{}]({})", l.name, l.url))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            let only = match platforms.as_slice() {
                [p] if p == "desktop" => " In the desktop app only.",
                [p] if p == "web" => " In the web build only.",
                _ => "",
            };
            let _ = writeln!(
                md,
                "{}{only} Source: {}{at}; licence: {license}. Files: {}.\n",
                k.what,
                k.source,
                k.files
                    .iter()
                    .map(|f| format!("`{f}`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            let _ = writeln!(
                md,
                "<details><summary>Notice</summary>\n\n```text\n{}\n```\n\n</details>\n",
                k.notice
            );
        }
    }
    let r = &c.rust_all;
    let _ = writeln!(
        md,
        "\n## Rust libraries\n\nThe game is built on open-source Rust libraries (crates): {} in the web build (the app and its Opus, SVG and chart rating workers) and {} in the desktop app (Linux, macOS and Windows). Their names, versions and licences, and the {} licence notices they ask to ship, are in [THIRD_PARTY_RUST.md](THIRD_PARTY_RUST.md) and on the Credits screen.",
        r.web.len(),
        r.desktop.len(),
        r.notices.len()
    );
    // Rust's standard library: what the toolchain says, worded so that
    // this file does not change with the toolchain (`--check` in CI).
    md.push_str("
Rust's standard library (`core`, `alloc` and `std`) is compiled into every build too. It is dual-licensed under the [Apache License 2.0](https://www.apache.org/licenses/LICENSE-2.0) and the [MIT License](https://opensource.org/license/mit), with parts under other permissive licences; its notices are the toolchain's own `share/doc/rust/COPYRIGHT-library.html` and `share/doc/rust/licenses/`, which the Credits screen carries as the toolchain that built the game ships them. Source: <https://github.com/rust-lang/rust/tree/main/library>.\n");
    if !c.tools.tool_names().is_empty() {
        md.push_str("\n## Tools\n\nTools whose output ships in the game, credited by courtesy (their code is not in it; `credits/tools.toml`):\n\n");
        for (name, made, link) in c.tools.tool_names() {
            let name = if link.is_empty() {
                name.to_string()
            } else {
                format!("[{name}]({link})")
            };
            let _ = writeln!(md, "- {name}: {made}");
        }
        let assistants = c.tools.assistant_names();
        if !assistants.is_empty() {
            let _ = writeln!(
                md,
                "\nCoding assistants: {}. Parts of the game's code and text were written with these coding assistants, and its Japanese text was reviewed with them.",
                assistants.join(", ")
            );
        }
    }
    md
}

/// THIRD_PARTY_RUST.md: both builds' crates and every notice.
fn render_rust_markdown(r: &crate::rust_credits::RustCredits) -> String {
    let mut md = String::new();
    md.push_str("# Rust libraries\n\n");
    md.push_str("<!-- Generated by `cargo run -p xtask -- gen-credits` from `cargo tree` and `cargo metadata`. Do not edit by hand. -->\n\n");
    md.push_str("The Rust libraries (crates) compiled into Dito Dito Infinito, each with its licence as it declares it and the one it is used under where it offers a choice, then the licence notices they ask to ship, each text once (from the crate's own files; the SPDX text from `LICENSES/` where a crate ships none). Procedural macros, build scripts and development dependencies are not in the binaries and are not listed.\n\n");
    for (title, list) in [
        (
            "Web build (the app and its Opus, SVG and chart rating workers, wasm32)",
            &r.web,
        ),
        ("Desktop app (Linux, macOS and Windows)", &r.desktop),
    ] {
        let _ = writeln!(md, "## {title}\n\n{} crates.\n", list.len());
        md.push_str(
            "| Crate | Version | Licence | Used under | Notices |\n|---|---|---|---|---|\n",
        );
        for k in list {
            let _ = writeln!(
                md,
                "| {} | {} | {} | {} | {} |",
                k.name,
                k.version,
                k.license,
                k.chosen,
                k.notices
                    .iter()
                    .map(|i| format!("[{}](#notice-{})", i + 1, i + 1))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
        md.push('\n');
        let sourced: Vec<_> = list.iter().filter(|k| !k.source_url.is_empty()).collect();
        if !sourced.is_empty() {
            md.push_str("Where the source of the libraries used under the Mozilla Public License 2.0 is (its section 3.2(a)): each is used unmodified, as published on crates.io, where its source can be downloaded.\n\n");
            md.push_str("| Crate | Version | Source | Repository |\n|---|---|---|---|\n");
            for k in sourced {
                let _ = writeln!(
                    md,
                    "| {} | {} | <{}> | {} |",
                    k.name,
                    k.version,
                    k.source_url,
                    if k.repository.is_empty() {
                        String::new()
                    } else {
                        format!("<{}>", k.repository)
                    }
                );
            }
            md.push('\n');
        }
    }
    md.push_str("## Notices\n\n");
    for (i, n) in r.notices.iter().enumerate() {
        let users: Vec<String> = r
            .web
            .iter()
            .chain(&r.desktop)
            .filter(|k| k.notices.contains(&i))
            .map(|k| format!("{} {}", k.name, k.version))
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        let _ = writeln!(
            md,
            "<a id=\"notice-{}\"></a>\n\n### {}. {} — {}\n\n```text\n{}\n```\n",
            i + 1,
            i + 1,
            n.license,
            users.join(", "),
            n.text.replace("```", "ʼʼʼ")
        );
    }
    md
}

/// What each part of a bundled work is licensed under, as its
/// provenance says: the licence's own link (its SPDX page where none is
/// named) and, apart, the page where its source declares it. A `url`
/// that is not the licence's own page, for a licence whose page is known,
/// is refused: that is `declared` (`what`: whose, for the message).
fn parts(what: &str, licenses: &[crate::songs::LicenseEntry]) -> Result<Vec<PartCredit>> {
    licenses
        .iter()
        .map(|l| {
            let own = license_url(&l.spdx);
            if !l.url.is_empty() && !own.is_empty() && l.url != own {
                bail!(
                    "{what}: {}'s url {:?} is not {}'s page ({own}); a page that declares the licence goes in `declared`",
                    l.part,
                    l.url,
                    l.spdx
                );
            }
            Ok(PartCredit {
                part: l.part.clone(),
                spdx: l.spdx.clone(),
                holders: l.holders.clone(),
                url: if l.url.is_empty() { own } else { l.url.clone() },
                declared: l.declared.clone(),
            })
        })
        .collect()
}

/// A line each part: `- **part**: holders — [licence](url)`, and where
/// its source declares the licence.
fn write_parts(md: &mut String, parts: &[PartCredit]) {
    for p in parts {
        let _ = write!(
            md,
            "- **{}**: {} — [{}]({})",
            p.part,
            p.holders.join(", "),
            license_name(&p.spdx),
            p.url
        );
        if !p.declared.is_empty() {
            let _ = write!(md, " (declared at [{}]({}))", p.declared, p.declared);
        }
        md.push('\n');
    }
}

impl CreditsJson {
    /// What `platform`'s file carries (`web` or `desktop`): its build's
    /// Rust libraries, its code from other projects, what is linked with
    /// its video decoder and the decoder's notice.
    fn for_platform(&mut self, platform: &str) -> Result<()> {
        let list = if platform == "web" {
            &self.rust_all.web
        } else {
            &self.rust_all.desktop
        };
        self.rust = Some(self.rust_all.section(list));
        self.code = self
            .code_all
            .iter()
            .filter(|(_, p)| in_build(p, platform))
            .map(|(c, _)| c.clone())
            .collect();
        self.video.components = self
            .components_all
            .iter()
            .filter(|(_, p)| in_build(p, platform))
            .map(|(c, _)| c.clone())
            .collect();
        self.video.notices = if platform == "web" {
            WEB_VIDEO_NOTICES
        } else {
            DESKTOP_VIDEO_NOTICES
        }
        .into();
        let mut roll = roll::roll(&self.sources(platform), &self.people, &self.tools)?;
        roll.thanks = self.thanks.clone();
        // Each chart's people, as the roll joins their spellings.
        for song in &mut self.songs {
            for c in &mut song.charts {
                c.people = if c.author.is_empty() {
                    Vec::new()
                } else {
                    roll::names_of(&self.people, &c.author)
                };
            }
        }
        self.roll = roll;
        Ok(())
    }

    /// What `platform`'s roll is made from, once [`Self::for_platform`]
    /// set its build's parts.
    fn sources<'a>(&'a self, platform: &'a str) -> roll::Sources<'a> {
        roll::Sources {
            songs: &self.songs,
            noteskins: &self.noteskins,
            all_skins: &self.all_skins,
            announcers: &self.announcers,
            fonts: &self.fonts,
            video: &self.video,
            code: &self.code,
            all_code: &self.code_flat,
            crates: self.rust.as_ref().map_or(0, |r| r.crates.len()),
            std: self.rust_std.as_ref(),
            platform,
            mit: &self.mit,
        }
    }
}

pub(crate) fn gen_credits(check: bool) -> Result<()> {
    let root = repo_root();
    let mut credits = collect(&root)?;
    let md = render_markdown(&credits);
    let rust_md = render_rust_markdown(&credits.rust_all);
    for (name, text) in [("CREDITS.md", &md), ("THIRD_PARTY_RUST.md", &rust_md)] {
        crate::generated(
            &root.join("credits").join(name),
            text,
            check,
            name,
            "gen-credits",
        )?;
    }
    let out_dir = root.join("target/credits");
    fs::create_dir_all(&out_dir)?;
    // Each build's roll, compiled into the game (committed, checked fresh
    // with the rest), and its details: the web's file (served, fetched by
    // the Credits screen) carries the web build's crates; the desktop's
    // its own. Both carry the roll's key.
    for (platform, details) in [("web", "credits.json"), ("desktop", "credits-desktop.json")] {
        credits.for_platform(platform)?;
        let compiled = compiled_roll(&credits.roll)?;
        credits.roll_key = compiled.key.clone();
        let name = format!("roll-{platform}.json");
        crate::generated(
            &root.join("credits").join(&name),
            &(serde_json::to_string_pretty(&compiled)? + "\n"),
            check,
            &name,
            "gen-credits",
        )?;
        let json = serde_json::to_string(&credits)? + "\n";
        write_if_changed(&out_dir.join(details), &json)?;
    }
    if !check {
        println!(
            "wrote credits/CREDITS.md, credits/roll-*.json and target/credits/credits.json ({} songs, {} fonts)",
            credits.songs.len(),
            credits.fonts.len()
        );
    }
    Ok(())
}

/// A build's roll with its key: the first 16 hex digits of the SHA-256
/// of its compact JSON. Nothing in a roll depends on the toolchain, the
/// machine or the day (xtask's `a_roll_names_no_toolchain_path_or_day`).
fn compiled_roll(roll: &Roll) -> Result<ddi_library::credits::CompiledRoll> {
    use sha2::Digest;
    let digest = sha2::Sha256::digest(serde_json::to_string(roll)?.as_bytes());
    let key: String = digest.iter().take(8).map(|b| format!("{b:02x}")).collect();
    Ok(ddi_library::credits::CompiledRoll {
        key,
        roll: roll.clone(),
    })
}

/// Written only where it differs ([`crate::generated`]).
fn write_if_changed(path: &Path, content: &str) -> Result<()> {
    crate::generated(path, content, false, "", "").map(|_| ())
}

/// MIT's copyright line to fill in (`LICENSES/MIT.txt`).
const MIT_HOLDERS: &str = "Copyright (c) <year> <copyright holders>";

/// MIT's notice `template` with a copyright line for each of `holders`
/// (the third-party code's, the roll's people's, a crate's that ships no
/// MIT text).
pub(crate) fn fill_mit(template: &str, holders: &[String]) -> String {
    let lines = holders
        .iter()
        .map(|h| format!("Copyright (c) {h}"))
        .collect::<Vec<_>>()
        .join("\n");
    template.replace(MIT_HOLDERS, &lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rolls the game compiles in name no toolchain, no path of this
    /// machine and no day, so they are the same wherever they are made
    /// (`gen-credits --check` in CI), and every one of their tiers has
    /// something in it.
    #[test]
    fn a_roll_names_no_toolchain_path_or_day() {
        let root = crate::repo_root();
        for platform in ["web", "desktop"] {
            let text =
                fs::read_to_string(root.join(format!("credits/roll-{platform}.json"))).unwrap();
            let c: ddi_library::credits::CompiledRoll = serde_json::from_str(&text).unwrap();
            assert_eq!(
                c.key,
                compiled_roll(&c.roll).unwrap().key,
                "{platform}: its key"
            );
            for bad in ["rustc", "/Users/", "/home/", "target/"] {
                assert!(!text.contains(bad), "{platform}: {bad:?} in its roll");
            }
            let r = &c.roll;
            assert!(
                !r.people.is_empty() && !r.songs.is_empty() && !r.groups.is_empty(),
                "{platform}"
            );
            assert!(
                !r.noteskins.is_empty() && !r.readings.is_empty() && !r.marks.is_empty(),
                "{platform}"
            );
            assert!(r.songs.iter().all(|s| !s.title.is_empty()), "{platform}");
        }
    }

    /// A credited file name's `*` (round EM3: Noto's flags beside its
    /// emoji) is any run of characters, and nothing else is loose.
    #[test]
    fn a_wildcard_names_its_files_alone() {
        let flags = "emoji_u1f1*_1f1*.png";
        assert!(wildcard(flags, "emoji_u1f1ef_1f1f5.png"));
        assert!(!wildcard(flags, "emoji_u1f1ef.png"));
        assert!(!wildcard(flags, "emoji_u1f600.png"));
        assert!(!wildcard(flags, "emoji_u1f1ef_1f1f5.png.txt"));
        assert!(wildcard("emoji_u*.png", "emoji_u1f600.png"));
        assert!(wildcard("a*", "a") && wildcard("*", "") && wildcard("ab", "ab"));
        assert!(!wildcard("ab", "abc") && !wildcard("a*b*b", "ab"));
        let root = crate::repo_root();
        assert!(matches_any(&root.join("assets/emotes/noto").join(flags)).unwrap());
        assert!(!matches_any(&root.join("assets/emotes/noto/nothing*here.png")).unwrap());
    }

    /// A song's record refuses a key it does not know, at its top level
    /// and in its tables.
    #[test]
    fn a_song_record_refuses_an_unknown_key() {
        let record = |extra: &str, part_extra: &str| {
            format!(
                "title = \"T\"\nartist = \"A\"\nmusic = \"m.ogg\"\n{extra}\n\
                 [source]\nurl = \"https://example.org/\"\n\n\
                 [[licenses]]\npart = \"charts\"\nspdx = \"CC-BY-4.0\"\nholders = [\"H\"]\n{part_extra}\n"
            )
        };
        let parse = |text: &str| toml::from_str::<crate::songs::Provenance>(text);
        assert!(parse(&record("", "declared = \"https://example.org/g\"")).is_ok());
        assert!(parse(&record("modified = [\"x\"]", "")).is_err());
        assert!(parse(&record("", "declares = \"https://example.org/g\"")).is_err());
    }

    /// An expression of several licences links each; a single one none;
    /// the entry's own link must be one of theirs.
    #[test]
    fn each_licence_of_an_expression_is_linked() {
        let cc0 = "https://creativecommons.org/publicdomain/zero/1.0/";
        let links = license_links("t", "MIT AND CC0-1.0 AND CC-BY-4.0", cc0).unwrap();
        let ids: Vec<&str> = links.iter().map(|l| l.spdx.as_str()).collect();
        assert_eq!(ids, ["MIT", "CC0-1.0", "CC-BY-4.0"]);
        assert_eq!(links[2].url, "https://creativecommons.org/licenses/by/4.0/");
        assert!(
            license_links("t", "MIT", "https://example.org/")
                .unwrap()
                .is_empty()
        );
        assert!(license_links("t", "MIT AND CC0-1.0", "https://example.org/").is_err());
        assert!(license_links("t", "(MIT OR Apache-2.0) AND CC0-1.0", cc0).is_err());
        assert!(license_links("t", "MIT AND LicenseRef-Nobody", cc0).is_err());
    }

    /// A commit is hexadecimal; anything else is a version.
    #[test]
    fn a_commit_is_hexadecimal() {
        assert!(is_commit("399a1c02"));
        assert!(is_commit("eb3fdd45f361e6ae8bb5e5ac75f90f7482d02c80"));
        assert!(!is_commit(
            "Human Base Meshes v1.4.1; local adaptation 399a1c02"
        ));
        assert!(!is_commit("abc12"));
    }

    /// A part's `url` is its licence's own page; a page that only declares
    /// the licence goes in `declared`, and is refused in `url`.
    #[test]
    fn a_part_links_its_licence_and_says_where_it_is_declared() {
        let entry = |url: &str, declared: &str| crate::songs::LicenseEntry {
            part: "charts".into(),
            spdx: "CC-BY-4.0".into(),
            holders: vec!["Someone".into()],
            url: url.into(),
            declared: declared.into(),
        };
        let guidelines = "https://projectoutfox.com/serenity-guidelines";
        let p = parts("t", &[entry("", guidelines)]).unwrap();
        assert_eq!(p[0].url, "https://creativecommons.org/licenses/by/4.0/");
        assert_eq!(p[0].declared, guidelines);
        assert!(parts("t", &[entry(guidelines, "")]).is_err());
        // A licence with no known page keeps its own link.
        let mut other = entry("https://example.org/licence", "");
        other.spdx = "LicenseRef-Something".into();
        assert_eq!(
            parts("t", &[other]).unwrap()[0].url,
            "https://example.org/licence"
        );
        // The bundled songs' charts say both.
        let root = crate::repo_root();
        for (id, prov, _) in crate::songs::scan(&root).unwrap() {
            let p = parts(&id, &prov.licenses).unwrap();
            let charts = p.iter().find(|p| p.part == "charts").expect("charts");
            assert_eq!(
                charts.url, "https://creativecommons.org/licenses/by/4.0/",
                "{id}"
            );
            assert_eq!(charts.declared, guidelines, "{id}");
        }
    }

    /// The code from other projects is in both builds (the DanOni
    /// importer's fonts, the desktop's alone, left with it). The web's
    /// decoder module links wasi-sdk's libc and builtins, the desktop's
    /// helper zlib alone.
    #[test]
    fn each_build_credits_what_it_ships() {
        let root = crate::repo_root();
        let code = code_credits(&root).unwrap();
        let in_web: Vec<&str> = code
            .iter()
            .filter(|(_, p)| in_build(p, "web"))
            .map(|(c, _)| c.name.as_str())
            .collect();
        let in_desktop = code.iter().filter(|(_, p)| in_build(p, "desktop")).count();
        assert_eq!(in_desktop, code.len());
        assert!(in_web.iter().all(|n| !n.contains("Ruffle importer")));
        assert_eq!(code.len(), in_web.len());
        let hand = &code
            .iter()
            .find(|(c, _)| c.name == "Dancing hand runtime assets")
            .unwrap()
            .0;
        assert!(hand.commit.is_empty());
        assert_eq!(
            hand.version,
            "Human Base Meshes v1.4.1; local adaptation 399a1c02"
        );
        assert_eq!(hand.licenses.len(), 3);
        let (_, components) = video_credit(&root).unwrap();
        let names = |platform| {
            components
                .iter()
                .filter(|(_, p)| in_build(p, platform))
                .map(|(c, _)| c.name.split(' ').next().unwrap().to_string())
                .collect::<Vec<_>>()
        };
        assert_eq!(names("web"), ["zlib", "wasi-libc", "LLVM"]);
        assert_eq!(names("desktop"), ["zlib"]);
    }

    /// Every bundled font is credited with its own copyright notice and
    /// the licence's text; the title's font from its record and notice.
    #[test]
    fn every_font_carries_its_notice() {
        let root = crate::repo_root();
        let dir = root.join("assets/fonts");
        let ofl = license_text(&root, "OFL-1.1").unwrap();
        let mut fonts = 0;
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if !matches!(
                path.extension().and_then(|e| e.to_str()),
                Some("ttf" | "otf")
            ) {
                continue;
            }
            let copyright = font_copyright(&path).unwrap();
            assert!(
                copyright.starts_with("Copyright") || copyright.starts_with('©'),
                "{}: {copyright}",
                path.display()
            );
            fonts += 1;
        }
        assert!(fonts >= 8);
        assert!(
            ofl.starts_with("Copyright (c) <dates>, <Copyright Holder>")
                || ofl.contains("SIL OPEN FONT LICENSE")
        );
        let title = title_font(&root).unwrap();
        assert!(title.title);
        assert_eq!(title.file, "Dosis ExtraBold (800)");
        assert_eq!(title.spdx, "OFL-1.1");
        assert!(
            title.holders.contains("The Dosis Project Authors"),
            "{}",
            title.holders
        );
        assert!(title.notice.contains("SIL OPEN FONT LICENSE"));
    }

    /// `assets/announcer-filters/PROVENANCE.toml` names each file there
    /// with its hash (a file it does not name, or a key it does not know,
    /// is refused), and the recipe that processes with them, which is in
    /// this repository and names exactly those files; how they were
    /// captured is a sentence, the capture being kept by the maintainers.
    #[test]
    fn the_announcer_filters_record_matches_its_files() {
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        #[allow(dead_code)]
        struct Record {
            what: String,
            license: String,
            captured_with: String,
            recipe: Vec<String>,
            capture: String,
            method: String,
            file: Vec<File>,
        }
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        #[allow(dead_code)]
        struct File {
            path: String,
            what: String,
            sha256: String,
        }
        use sha2::Digest;
        let root = crate::repo_root();
        let dir = root.join("assets/announcer-filters");
        let r: Record =
            toml::from_str(&fs::read_to_string(dir.join("PROVENANCE.toml")).unwrap()).unwrap();
        for path in &r.recipe {
            assert!(root.join(path).is_file(), "{path}");
        }
        assert!(!r.capture.trim().is_empty());
        // The recipe's settings name the responses, from their own folder.
        let settings = r
            .recipe
            .iter()
            .find(|p| p.ends_with(".json"))
            .expect("the recipe's settings");
        let json: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(root.join(settings)).unwrap()).unwrap();
        let from = root.join(settings).parent().unwrap().to_path_buf();
        let mut used: Vec<String> = ["eq_ir", "space_ir"]
            .iter()
            .map(|k| {
                let p = from.join(json[*k].as_str().unwrap());
                let p = p
                    .canonicalize()
                    .unwrap_or_else(|e| panic!("{}: {e}", p.display()));
                assert_eq!(
                    p.parent(),
                    Some(dir.canonicalize().unwrap().as_path()),
                    "{k}"
                );
                p.file_name().unwrap().to_string_lossy().into_owned()
            })
            .collect();
        let mut named: Vec<String> = r.file.iter().map(|f| f.path.clone()).collect();
        for f in &r.file {
            let bytes = fs::read(dir.join(&f.path)).unwrap();
            let hash: String = sha2::Sha256::digest(&bytes)
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect();
            assert_eq!(hash, f.sha256, "{}", f.path);
        }
        let mut there: Vec<String> = fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|n| n != "PROVENANCE.toml")
            .collect();
        named.sort();
        there.sort();
        used.sort();
        assert_eq!(named, there);
        assert_eq!(used, named);
    }
}
