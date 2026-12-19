//! The credits (plan `ui-core`, step 6.4): `credits/credits.json`
//! (written by `xtask gen-credits`, the attribution the bundled works'
//! licences require) as a [`PageDoc`]: the songs, the noteskins, our
//! announcers (what made them, what their voices learned from), the
//! fonts (each with its notice: its copyright and its licence's text),
//! the video decoder (FFmpeg, from `video/FFMPEG.toml`, with its licence
//! texts: the web's module or the desktop's helper), the code from other
//! projects, every source a link, and the Rust libraries of the build
//! (folded: the web's in `credits.json`, the desktop's in
//! `credits-desktop.json`, each file its own build's), with their
//! notices and, for those under a licence that asks for it, where their
//! source is.

use ddi_l10n::UiText;
use ddi_l10n::msg::pages as pm;
use serde::Deserialize;

pub use ddi_library::credits::{
    AnnouncerCredit, ChartCredit, CodeCredit, ComponentCredit, FontCredit, LicenseLink,
    PartCredit, Roll, SkinCredit, SongCredit, StdCredit, TrainedOnCredit, VideoCredit,
};

use super::page::{Block, PageDoc, PageTitle};

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Credits {
    pub songs: Vec<SongCredit>,
    #[serde(default)]
    pub noteskins: Vec<SkinCredit>,
    #[serde(default)]
    pub announcers: Vec<AnnouncerCredit>,
    pub fonts: Vec<FontCredit>,
    pub video: VideoCredit,
    #[serde(default)]
    pub code: Vec<CodeCredit>,
    /// The build's Rust libraries and their licences' notices.
    #[serde(default)]
    pub rust: Option<RustCredits>,
    /// Rust's standard library, as the toolchain that built the game
    /// ships its notices.
    #[serde(default)]
    pub rust_std: Option<StdCredit>,
    /// What the roll shows (plan `credits`, 5.2), made by the
    /// generator.
    #[serde(default)]
    pub roll: Roll,
    /// The key of the roll these details belong to
    /// ([`ddi_library::credits::CompiledRoll`]): the screen takes them
    /// only with its own compiled-in roll's (round CR1b).
    #[serde(default)]
    pub roll_key: String,
    /// Whether the details are here: a file read is; the compiled-in
    /// roll alone ([`Credits::without_details`]) is not.
    #[serde(skip)]
    pub details: Details,
}

/// Whether the credits' details (notices, licence texts, crate lists)
/// came with the compiled-in roll (plan `credits`, round CR1b).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Details {
    /// Read, with the roll's own key.
    #[default]
    Here,
    /// Being read (the web's fetch).
    Loading,
    /// Not there, unreadable or another roll's.
    Absent,
}

impl Details {
    pub fn name(self) -> &'static str {
        match self {
            Details::Here => "here",
            Details::Loading => "loading",
            Details::Absent => "absent",
        }
    }
}

impl Credits {
    /// The compiled-in roll with no details (yet).
    pub fn without_details(roll: Roll, details: Details) -> Credits {
        Credits {
            roll,
            details,
            ..Credits::default()
        }
    }

    /// `read` (the build's details file) over the compiled-in `roll`:
    /// its details where its key is `key`, else the roll alone, absent.
    pub fn over(roll: Roll, key: &str, read: Result<Credits, String>) -> Credits {
        match read {
            Ok(c) if c.roll_key == key && !key.is_empty() => Credits {
                roll,
                details: Details::Here,
                ..c
            },
            _ => Credits::without_details(roll, Details::Absent),
        }
    }
}

/// A build's compiled-in roll from its file's text (`credits/roll-web.json`,
/// `credits/roll-desktop.json`, which each shell `include_str!`s).
pub fn compiled(json: &str) -> ddi_library::credits::CompiledRoll {
    // Checked by the generator and the tests: never unreadable.
    serde_json::from_str(json).unwrap_or_default()
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct RustCredits {
    pub crates: Vec<RustCrate>,
    pub notices: Vec<RustNotice>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct RustCrate {
    pub name: String,
    pub version: String,
    /// As the crate declares it.
    pub license: String,
    /// What it is used under.
    pub chosen: String,
    /// Indices into [`RustCredits::notices`].
    pub notices: Vec<usize>,
    /// Its repository, as it declares it.
    #[serde(default)]
    pub repository: String,
    /// Where its source is, for a licence that asks to say so (MPL-2.0):
    /// its page on crates.io; empty for the rest.
    #[serde(default)]
    pub source_url: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct RustNotice {
    pub license: String,
    pub text: String,
    /// `name version` of the crates it covers.
    pub crates: Vec<String>,
}

/// The game's own source.
pub const SOURCE: &str = "https://github.com/sugoijan/ditoditoinfinito";

/// The privacy note's page on the game's site, beside the game's own page
/// (`site/privacy.html`): relative, so the web opens the one beside the
/// page it runs from and desktop the one beside its site
/// (`ddi_desktop::online::site`); its Japanese part where the game speaks
/// Japanese.
pub fn privacy_url() -> String {
    let lang = ddi_l10n::current().tag;
    if lang == "ja" || lang.starts_with("ja-") {
        "privacy.html#ja".into()
    } else {
        "privacy.html".into()
    }
}

/// The privacy note (the stats proposal's step 1, 2026-11-16): what the
/// game and its online server keep, and the usage totals the server
/// counts, folded near the top of the credits, as the site's page says
/// it; the multiplayer home and Options link to the page. Written in
/// plain language since 2026-11-22: each part's text is one message
/// whose paragraphs are separated by an empty line and whose lists are
/// lines starting with "• " (the page has no list of its own).
pub fn privacy(platform: &str) -> Block {
    fn part(body: &mut Vec<Block>, heading: UiText, text: UiText) {
        body.push(Block::Subheading(heading.into()));
        body.push(Block::Text(text.into()));
    }
    let mut body = vec![Block::Text(pm::privacy_intro().into())];
    part(
        &mut body,
        pm::privacy_alone_heading(),
        pm::privacy_alone(platform),
    );
    part(
        &mut body,
        pm::privacy_sign_in_heading(),
        pm::privacy_sign_in(platform),
    );
    part(&mut body, pm::privacy_rooms_heading(), pm::privacy_rooms());
    part(&mut body, pm::privacy_songs_heading(), pm::privacy_songs());
    part(
        &mut body,
        pm::privacy_songs_ahead_heading(),
        pm::privacy_songs_ahead(platform),
    );
    part(
        &mut body,
        pm::privacy_twitch_heading(),
        pm::privacy_twitch(),
    );
    part(
        &mut body,
        pm::privacy_twitch_chat_heading(),
        pm::privacy_twitch_chat(),
    );
    part(&mut body, pm::privacy_kick_heading(), pm::privacy_kick());
    part(
        &mut body,
        pm::privacy_audience_heading(),
        pm::privacy_audience(),
    );
    part(
        &mut body,
        pm::privacy_stats_heading(),
        pm::privacy_stats(platform),
    );
    body.push(Block::Text(pm::privacy_stats_kept().into()));
    part(
        &mut body,
        pm::privacy_stats_game_heading(platform),
        pm::privacy_stats_game(platform),
    );
    part(
        &mut body,
        pm::privacy_sessions_heading(),
        pm::privacy_sessions(),
    );
    part(
        &mut body,
        pm::privacy_errors_heading(),
        pm::privacy_errors(platform),
    );
    part(&mut body, pm::privacy_logs_heading(), pm::privacy_logs());
    part(
        &mut body,
        pm::privacy_questions_heading(),
        pm::privacy_questions(),
    );
    body.push(Block::Link {
        label: pm::credits_source(SOURCE).into(),
        url: SOURCE.into(),
    });
    body.push(Block::Link {
        label: pm::privacy_page(platform).into(),
        url: privacy_url(),
    });
    Block::Fold {
        id: PRIVACY_FOLD.into(),
        label: pm::privacy().into(),
        body,
    }
}

/// The privacy note's fold's id (the page names it `fold:privacy`).
pub const PRIVACY_FOLD: &str = "privacy";

/// The terms of use's page on the game's site, beside the privacy note's
/// (`site/terms.html`), relative as [`privacy_url`] is; its Japanese part
/// where the game speaks Japanese.
pub fn terms_url() -> String {
    let lang = ddi_l10n::current().tag;
    if lang == "ja" || lang.starts_with("ja-") {
        "terms.html#ja".into()
    } else {
        "terms.html".into()
    }
}

/// The terms of use (round TU, 2026-11-25, a draft for the maintainer's
/// approval): the rules for the online service, what may be uploaded, who
/// can read an upload and for how long, and how to report one; a fold
/// after the privacy note, as the site's page says them, written the same
/// way (each part one message, its paragraphs separated by an empty line,
/// its lists lines starting with "• ").
pub fn terms(platform: &str) -> Block {
    let parts = [
        (pm::terms_about_heading(), pm::terms_about()),
        (pm::terms_who_heading(), pm::terms_who()),
        (pm::terms_sign_in_heading(), pm::terms_sign_in()),
        (pm::terms_upload_heading(), pm::terms_upload()),
        (pm::terms_readers_heading(), pm::terms_readers()),
        (pm::terms_behavior_heading(), pm::terms_behavior()),
        (pm::terms_ours_heading(), pm::terms_ours()),
        (pm::terms_promise_heading(), pm::terms_promise()),
        (pm::terms_report_heading(), pm::terms_report()),
        (pm::terms_changes_heading(), pm::terms_changes()),
        (pm::terms_questions_heading(), pm::terms_questions()),
    ];
    let mut body = vec![Block::Text(pm::terms_intro().into())];
    for (heading, text) in parts {
        body.push(Block::Subheading(heading.into()));
        body.push(Block::Text(text.into()));
    }
    body.push(Block::Link {
        label: pm::credits_source(SOURCE).into(),
        url: SOURCE.into(),
    });
    body.push(Block::Link {
        label: pm::terms_page(platform).into(),
        url: terms_url(),
    });
    Block::Fold {
        id: TERMS_FOLD.into(),
        label: pm::terms().into(),
        body,
    }
}

/// The terms of use's fold's id (the page names it `fold:terms`).
pub const TERMS_FOLD: &str = "terms";

pub fn parse(json: &str) -> Result<Credits, String> {
    serde_json::from_str(json).map_err(|e| e.to_string())
}

/// A commit's first ten characters (whatever it holds: never cut inside
/// a character).
pub(super) fn short(commit: &str) -> &str {
    commit
        .char_indices()
        .nth(10)
        .map_or(commit, |(i, _)| &commit[..i])
}

/// What is not ours to translate (a title, an author, a license's name,
/// a notice), as the page shows it.
pub(super) fn data(text: impl AsRef<str>) -> String {
    UiText::data(text).into()
}

fn source(url: &str, path: &str, commit: &str, retrieved: &str) -> Vec<Block> {
    vec![
        Block::Link {
            label: pm::credits_source(url).into(),
            url: url.into(),
        },
        Block::Muted(
            if retrieved.is_empty() {
                pm::credits_commit_folder(short(commit), path)
            } else {
                pm::credits_commit_folder_retrieved(short(commit), path, retrieved)
            }
            .into(),
        ),
    ]
}

/// A link each part to its licence, then one to the page where its
/// source declares that licence, where its record names it
/// (`PartCredit::declared`).
fn parts(parts: &[PartCredit]) -> Vec<Block> {
    let mut b = Vec::new();
    for p in parts {
        b.push(Block::Link {
            label: data(format!("{}: {} — {}", p.part, p.holders.join(", "), p.spdx)),
            url: p.url.clone(),
        });
        // Where the part's source declares that license, where its record
        // names the page.
        if !p.declared.is_empty() {
            b.push(Block::Link {
                label: pm::credits_declared(&p.part, &p.declared).into(),
                url: p.declared.clone(),
            });
        }
    }
    b
}

fn excluded_and_modified(excluded: &[String], modifications: &[String]) -> Vec<Block> {
    let mut v = Vec::new();
    if !excluded.is_empty() {
        v.push(Block::Muted(
            pm::credits_not_included(excluded.join("; ")).into(),
        ));
    }
    v.push(Block::Muted(
        if modifications.is_empty() {
            pm::credits_no_modifications()
        } else {
            pm::credits_modifications(modifications.join("; "))
        }
        .into(),
    ));
    v
}

/// The page: what the Yew credits showed, in the same order.
pub fn doc(c: &Credits, platform: super::data::Platform) -> PageDoc {
    let mut b = vec![Block::Text(pm::credits_about().into())];
    b.push(Block::Link {
        label: pm::credits_source(SOURCE).into(),
        url: SOURCE.into(),
    });
    b.push(privacy(platform.l10n()));
    b.push(terms(platform.l10n()));
    b.push(Block::Heading(pm::credits_songs().into()));
    for s in &c.songs {
        b.push(Block::Subheading(data(format!(
            "{} — {}",
            s.title, s.artist
        ))));
        b.extend(source(
            &s.source_url,
            &s.source_path,
            &s.source_commit,
            &s.retrieved,
        ));
        b.extend(parts(&s.parts));
        if !s.chart_authors.is_empty() {
            let authors: Vec<String> = s
                .chart_authors
                .iter()
                .map(|(a, charts)| format!("{a} ({})", charts.join(", ")))
                .collect();
            b.push(Block::Text(
                pm::credits_chart_authors(authors.join(" ")).into(),
            ));
        }
        b.extend(excluded_and_modified(&s.excluded, &s.modifications));
    }
    if !c.noteskins.is_empty() {
        b.push(Block::Heading(pm::credits_noteskins().into()));
        for k in &c.noteskins {
            b.push(Block::Subheading(data(format!(
                "{} — {}",
                k.name, k.author
            ))));
            b.extend(source(
                &k.source_url,
                &k.source_path,
                &k.source_commit,
                &k.retrieved,
            ));
            b.extend(parts(&k.parts));
            b.extend(excluded_and_modified(&k.excluded, &k.modifications));
        }
    }
    if !c.announcers.is_empty() {
        b.push(Block::Heading(pm::credits_announcers().into()));
        for a in &c.announcers {
            b.push(Block::Subheading(data(format!(
                "{} — {}",
                a.name, a.author
            ))));
            b.push(Block::Text(data(format!(
                "{}: {}",
                a.language, a.made_with
            ))));
            b.push(Block::Link {
                label: pm::credits_model(&a.model_url).into(),
                url: a.model_url.clone(),
            });
            b.push(Block::Muted(
                if a.made.is_empty() {
                    pm::credits_revision(short(&a.revision))
                } else {
                    pm::credits_revision_made(short(&a.revision), &a.made)
                }
                .into(),
            ));
            b.extend(parts(&a.parts));
            for t in &a.trained_on {
                b.push(Block::Link {
                    label: pm::credits_learned_from(
                        &t.voice,
                        &t.what,
                        t.holders.join(", "),
                        &t.spdx,
                    )
                    .into(),
                    url: t.url.clone(),
                });
            }
        }
    }
    b.push(Block::Heading(pm::credits_fonts().into()));
    for (i, f) in c.fonts.iter().enumerate() {
        b.push(Block::Text(data(format!(
            "{}: {} — {}",
            f.file, f.holders, f.spdx
        ))));
        if f.title {
            b.push(Block::Muted(pm::credits_font_title().into()));
        }
        b.push(Block::Link {
            label: pm::credits_source_link().into(),
            url: f.source.clone(),
        });
        if !f.license_url.is_empty() {
            b.push(Block::Link {
                label: pm::credits_license_link().into(),
                url: f.license_url.clone(),
            });
        }
        if !f.modified.is_empty() {
            b.push(Block::Muted(pm::credits_modified(&f.modified).into()));
        }
        if !f.notice.is_empty() {
            b.push(Block::Fold {
                id: format!("font-notice{i}"),
                label: pm::credits_notice().into(),
                body: vec![Block::Mono(f.notice.clone())],
            });
        }
    }
    let v = &c.video;
    // Each build's own decoder: the web's module or the desktop's helper,
    // each built with flags of its own.
    let configure = match platform {
        super::data::Platform::Desktop if !v.native_configure.is_empty() => &v.native_configure,
        _ => &v.configure,
    };
    let tarball = v.tarball.rsplit('/').next().unwrap_or(&v.tarball);
    let platform = platform.l10n();
    b.push(Block::Heading(pm::credits_video().into()));
    b.push(Block::Text(
        pm::credits_video_about(platform, &v.name, &v.version, &v.spdx, &v.tarball_sha256).into(),
    ));
    b.push(Block::Link {
        label: data(format!("{} {}", v.name, v.version)),
        url: v.homepage.clone(),
    });
    b.push(Block::Link {
        label: pm::credits_video_source(tarball).into(),
        url: v.tarball.clone(),
    });
    b.push(Block::Link {
        label: pm::credits_video_release().into(),
        url: v.tarball_url.clone(),
    });
    b.push(Block::Link {
        label: pm::credits_video_tag().into(),
        url: v.source_url.clone(),
    });
    for comp in &v.components {
        b.push(Block::Link {
            label: data(format!("{} — {}", comp.name, comp.spdx)),
            url: comp.url.clone(),
        });
    }
    b.push(Block::Link {
        label: pm::credits_video_licenses().into(),
        url: v.notices.clone(),
    });
    b.push(Block::Muted(
        pm::credits_video_licenses_where(platform).into(),
    ));
    b.push(Block::Fold {
        id: "configure".into(),
        label: pm::credits_configure().into(),
        body: vec![Block::Mono(configure.join("\n"))],
    });
    if !c.code.is_empty() {
        b.push(Block::Heading(pm::credits_code().into()));
        for (i, k) in c.code.iter().enumerate() {
            b.push(Block::Subheading(data(&k.name)));
            b.push(Block::Text(data(&k.what)));
            // A brand's file has no commit (round TL): its holders alone;
            // a version that is no commit shown whole.
            let holders = k.holders.join("; ");
            b.push(Block::Muted(if !k.commit.is_empty() {
                pm::credits_holders_commit(holders, short(&k.commit)).into()
            } else if !k.version.is_empty() {
                pm::credits_holders_version(holders, &k.version).into()
            } else {
                data(&holders)
            }));
            b.push(Block::Link {
                label: pm::credits_source_link().into(),
                url: k.source.clone(),
            });
            if k.licenses.is_empty() {
                b.push(Block::Link {
                    label: data(&k.license),
                    url: k.license_url.clone(),
                });
            } else {
                // An expression of several licences: a link each.
                for l in &k.licenses {
                    b.push(Block::Link {
                        label: data(&l.name),
                        url: l.url.clone(),
                    });
                }
            }
            b.push(Block::Fold {
                id: format!("notice{i}"),
                label: pm::credits_notice().into(),
                body: vec![Block::Mono(k.notice.clone())],
            });
        }
    }
    if let Some(r) = &c.rust {
        b.extend(rust(r, platform));
    }
    b.push(Block::Gap);
    PageDoc {
        title: title(),
        blocks: b,
    }
}

/// The page's title.
fn title() -> PageTitle {
    PageTitle::new(pm::credits_title(), pm::credits_heading())
}

/// The Rust libraries: what they are, then the list and the notices,
/// folded (a few hundred lines unfolded); `platform`: whose build
/// ([`super::data::Platform::l10n`]).
fn rust(r: &RustCredits, platform: &str) -> Vec<Block> {
    let mut b = vec![
        Block::Heading(pm::credits_rust().into()),
        Block::Text(pm::credits_rust_about(platform, r.crates.len()).into()),
    ];
    // Where the source is of those whose licence asks to say so (the
    // MPL-2.0): each crate's page on crates.io, then the repositories.
    let sourced: Vec<&RustCrate> = r
        .crates
        .iter()
        .filter(|k| !k.source_url.is_empty())
        .collect();
    if !sourced.is_empty() {
        b.push(Block::Text(pm::credits_rust_source().into()));
        let mut repositories: Vec<&str> = Vec::new();
        for k in &sourced {
            b.push(Block::Link {
                label: data(format!("{} {}", k.name, k.version)),
                url: k.source_url.clone(),
            });
            if !k.repository.is_empty() && !repositories.contains(&k.repository.as_str()) {
                repositories.push(&k.repository);
            }
        }
        for url in repositories {
            b.push(Block::Link {
                label: pm::credits_repository(url).into(),
                url: url.into(),
            });
        }
    }
    b.push(Block::Fold {
        id: "rust-crates".into(),
        label: pm::credits_rust_crates(r.crates.len()).into(),
        body: r
            .crates
            .iter()
            .map(|k| {
                let notices = k
                    .notices
                    .iter()
                    .map(|i| (i + 1).to_string())
                    .collect::<Vec<_>>()
                    .join(", ");
                Block::Muted(
                    if k.chosen == k.license {
                        pm::credits_rust_crate(&k.name, &k.version, &k.license, notices)
                    } else {
                        pm::credits_rust_crate_chosen(
                            &k.name, &k.version, &k.license, &k.chosen, notices,
                        )
                    }
                    .into(),
                )
            })
            .collect(),
    });
    b.push(Block::Fold {
        id: "rust-notices".into(),
        label: pm::credits_rust_notices(r.notices.len()).into(),
        body: r
            .notices
            .iter()
            .enumerate()
            .map(|(i, n)| {
                // A fold's label is one line: a few names, the rest inside.
                let number = (i + 1).to_string();
                let label = match n.crates.as_slice() {
                    [a, b, rest @ ..] if !rest.is_empty() => {
                        pm::credits_rust_notice_more(&number, &n.license, a, b, rest.len())
                    }
                    names => pm::credits_rust_notice(&number, &n.license, names.join(", ")),
                };
                let mut body = Vec::new();
                if n.crates.len() > 2 {
                    body.push(Block::Muted(
                        pm::credits_rust_notice_for(n.crates.join(", ")).into(),
                    ));
                }
                body.push(Block::Mono(n.text.clone()));
                Block::Fold {
                    id: format!("rust-notice{i}"),
                    label: label.into(),
                    body,
                }
            })
            .collect(),
    });
    b
}

/// While the file loads, or when it could not be read.
pub fn waiting(error: Option<&str>) -> PageDoc {
    PageDoc {
        title: title(),
        blocks: vec![match error {
            None => Block::Muted(pm::credits_loading().into()),
            Some(e) => Block::Text(pm::credits_unreadable(super::errors::error_text(e)).into()),
        }],
    }
}

/// A small sample (the developer routes, tests): `sample::CREDITS`.
pub fn sample() -> Credits {
    parse(super::sample::CREDITS).expect("the sample parses")
}

#[cfg(test)]
mod rust_tests {
    use super::*;

    fn link_to<'a>(d: &'a PageDoc, url: &str) -> Option<&'a str> {
        d.blocks.iter().find_map(|b| match b {
            Block::Link { label, url: u } if u == url => Some(label.as_str()),
            _ => None,
        })
    }

    /// Each font links its licence and folds its notice (its copyright
    /// and the licence's text, what the OFL asks a copy to carry); the
    /// title's font says no file of it ships.
    #[test]
    fn a_font_links_its_licence_and_folds_its_notice() {
        let d = doc(&sample(), Default::default());
        let folds: Vec<(&str, &Vec<Block>)> = d
            .blocks
            .iter()
            .filter_map(|b| match b {
                Block::Fold { id, body, .. } if id.starts_with("font-notice") => {
                    Some((id.as_str(), body))
                }
                _ => None,
            })
            .collect();
        assert_eq!(folds.len(), 2);
        assert_eq!(folds[0].0, "font-notice0");
        assert!(
            matches!(&folds[1].1[0], Block::Mono(t) if t.starts_with("Copyright 2011 The Dosis"))
        );
        assert_eq!(
            link_to(&d, "https://openfontlicense.org/"),
            Some(pm::credits_license_link().to_string().as_str())
        );
        assert!(
            d.blocks
                .contains(&Block::Muted(pm::credits_font_title().into()))
        );
    }

    /// The desktop's decoder fold shows the helper's own flags; the web's
    /// the module's.
    #[test]
    fn each_build_shows_its_own_decoder_flags() {
        let flags = |platform| {
            doc(&sample(), platform)
                .blocks
                .into_iter()
                .find_map(|b| match b {
                    Block::Fold { id, body, .. } if id == "configure" => Some(body),
                    _ => None,
                })
                .expect("the fold")
        };
        assert_eq!(
            flags(super::super::data::Platform::Web),
            [Block::Mono(
                "--disable-everything\n--enable-decoder=h264\n--enable-small".into()
            )]
        );
        assert_eq!(
            flags(super::super::data::Platform::Desktop),
            [Block::Mono(
                "--disable-everything\n--enable-pic\n--enable-decoder=h264".into()
            )]
        );
    }

    /// A version that is not a commit is shown whole, and an expression
    /// of several licences links each one.
    #[test]
    fn a_version_shows_whole_and_each_licence_links() {
        let d = doc(&sample(), Default::default());
        let at = d
            .blocks
            .iter()
            .position(|b| *b == Block::Subheading("A hand".into()))
            .expect("the entry");
        assert_eq!(
            d.blocks[at + 2],
            Block::Muted(
                pm::credits_holders_version("Someone", "Meshes v1.4.1; local adaptation").into()
            )
        );
        let link = |label: &str, url: &str| Block::Link {
            label: label.into(),
            url: url.into(),
        };
        assert_eq!(
            d.blocks[at + 4..at + 6],
            [
                link("MIT", "https://opensource.org/license/mit"),
                link(
                    "CC0 1.0",
                    "https://creativecommons.org/publicdomain/zero/1.0/"
                ),
            ]
        );
        assert!(matches!(&d.blocks[at + 6], Block::Fold { .. }));
    }

    /// A song's part links its licence, then the page where its source
    /// declares it, where its record names one.
    #[test]
    fn a_part_links_its_licence_then_where_it_is_declared() {
        let d = doc(&sample(), Default::default());
        let license = "https://creativecommons.org/licenses/by/4.0/";
        let at = d
            .blocks
            .iter()
            .position(|b| {
                matches!(b, Block::Link { label, url }
                    if url == license && format!("{label:?}").contains("charts"))
            })
            .expect("the charts' licence link");
        assert_eq!(
            d.blocks[at + 1],
            Block::Link {
                label: pm::credits_declared("charts", "https://example.org/guidelines").into(),
                url: "https://example.org/guidelines".into(),
            }
        );
        // The music's record names no such page: its licence link alone.
        assert!(matches!(&d.blocks[at - 1], Block::Link { url, .. } if url == license));
        let declared = d
            .blocks
            .iter()
            .filter(
                |b| matches!(b, Block::Link { url, .. } if url == "https://example.org/guidelines"),
            )
            .count();
        assert_eq!(declared, 1);
    }

    /// The libraries under the MPL-2.0 say where their source is, outside
    /// the folds: crates.io's page, then the repository.
    #[test]
    fn mpl_libraries_say_where_their_source_is() {
        let d = doc(&sample(), Default::default());
        let at = |b: &Block| d.blocks.iter().position(|x| x == b).expect("the block");
        let about = at(&Block::Text(pm::credits_rust_source().into()));
        assert_eq!(
            d.blocks[about + 1],
            Block::Link {
                label: "symphonia 0.6.1".into(),
                url: "https://crates.io/crates/symphonia/0.6.1".into(),
            }
        );
        assert_eq!(
            d.blocks[about + 2],
            Block::Link {
                label: pm::credits_repository("https://example.org/symphonia").into(),
                url: "https://example.org/symphonia".into(),
            }
        );
        assert!(matches!(&d.blocks[about + 3], Block::Fold { id, .. } if id == "rust-crates"));
    }

    /// The Rust libraries come last, folded: the list and the notices.
    #[test]
    fn rust_libraries_are_a_folded_section() {
        let d = doc(&sample(), Default::default());
        let at = d
            .blocks
            .iter()
            .position(|b| *b == Block::Heading(pm::credits_rust().into()))
            .expect("the section");
        let folds: Vec<&str> = d.blocks[at..]
            .iter()
            .filter_map(|b| match b {
                Block::Fold { id, .. } => Some(id.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(folds, ["rust-crates", "rust-notices"]);
        let Some(Block::Fold { body, .. }) = d
            .blocks
            .iter()
            .find(|b| matches!(b, Block::Fold { id, .. } if id == "rust-crates"))
        else {
            unreachable!()
        };
        assert_eq!(
            body[1],
            Block::Muted("serde 1.0.0 — MIT OR Apache-2.0, used under MIT (notice 2)".into())
        );
    }

    /// Our announcers follow the noteskins, each voice's recordings
    /// credited with a link to them.
    #[test]
    fn announcers_credit_what_their_voices_learned_from() {
        let d = doc(&sample(), Default::default());
        let at = |b: &Block| d.blocks.iter().position(|x| x == b).expect("the block");
        let heading = at(&Block::Heading(pm::credits_announcers().into()));
        assert!(heading > at(&Block::Heading(pm::credits_noteskins().into())));
        assert!(heading < at(&Block::Heading(pm::credits_fonts().into())));
        assert_eq!(
            d.blocks[heading + 1],
            Block::Subheading("ガキンさん — すごいジャン".into())
        );
        assert!(
            d.blocks.contains(&Block::Link {
                label: "its voice (jm_kumo) learned from A reading (a corpus): A broadcaster — \
                    CC-BY-3.0"
                    .into(),
                url: "https://example.org/reading".into(),
            })
        );
    }

    /// The privacy note is a fold after the game's source, before the
    /// songs, ending with the link to its page; Japanese opens its part.
    #[test]
    fn the_privacy_note_is_a_fold_near_the_top() {
        let d = doc(&sample(), Default::default());
        let at = d
            .blocks
            .iter()
            .position(|b| matches!(b, Block::Fold { id, .. } if id == PRIVACY_FOLD))
            .expect("the fold");
        assert_eq!(at, 2);
        let Block::Fold { label, body, .. } = &d.blocks[at] else {
            unreachable!()
        };
        assert_eq!(label, "Privacy");
        assert!(matches!(body.last(), Some(Block::Link { url, .. }) if url == "privacy.html"));
        assert!(
            body.iter()
                .any(|b| matches!(b, Block::Subheading(h) if h == "Usage statistics"))
        );
    }

    /// The terms of use are a fold right after the privacy note, ending
    /// with the link to their page, with the contact for reports and the
    /// same lifetimes as the note.
    #[test]
    fn the_terms_are_a_fold_after_the_privacy_note() {
        let d = doc(&sample(), Default::default());
        let at = d
            .blocks
            .iter()
            .position(|b| matches!(b, Block::Fold { id, .. } if id == TERMS_FOLD))
            .expect("the fold");
        assert!(matches!(&d.blocks[at - 1], Block::Fold { id, .. } if id == PRIVACY_FOLD));
        let Block::Fold { label, body, .. } = &d.blocks[at] else {
            unreachable!()
        };
        assert_eq!(label, "Terms of use");
        assert!(matches!(body.last(), Some(Block::Link { url, .. }) if url == "terms.html"));
        let text: String = body
            .iter()
            .filter_map(|b| match b {
                Block::Text(t) => Some(t.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(text.contains("write to me@sugoijan.dev"));
        let Block::Fold { body: note, .. } = privacy("web") else {
            unreachable!()
        };
        let lifetime = "Then nobody can read its songs one day after the room last showed that it \
            was open. The server deletes them within the next hour.";
        assert!(text.contains(lifetime));
        assert!(
            note.iter()
                .any(|b| matches!(b, Block::Text(t) if t.contains(lifetime)))
        );
        // Round TU2: a key's links last from one hour to one month (no
        // expiry is the administrator's alone), in both; and both speak
        // as one person.
        let keyed = "from one hour to one month";
        assert!(text.contains(keyed));
        let expiry = "The expiry can be from one hour to one month.";
        assert!(
            note.iter()
                .any(|b| matches!(b, Block::Text(t) if t.contains(expiry)))
        );
        assert!(text.contains("I read these reports myself"));
        for t in [text.as_str()]
            .into_iter()
            .chain(note.iter().filter_map(|b| match b {
                Block::Text(t) => Some(t.as_str()),
                _ => None,
            }))
        {
            for we in [" we ", "We ", " us ", "Our ", " our "] {
                assert!(!t.contains(we), "{we:?} in {t:?}");
            }
        }
    }

    /// The note in plain language (2026-11-22): a part's paragraphs are
    /// separated by an empty line and its lists are lines starting with
    /// "• ", as the messages write them, on each platform.
    #[test]
    fn the_privacy_note_keeps_its_paragraphs_and_lists() {
        for platform in ["web", "desktop"] {
            let Block::Fold { body, .. } = privacy(platform) else {
                unreachable!()
            };
            let texts: Vec<&str> = body
                .iter()
                .filter_map(|b| match b {
                    Block::Text(t) => Some(t.as_str()),
                    _ => None,
                })
                .collect();
            let rooms = texts
                .iter()
                .find(|t| t.starts_with("A room keeps what its members see:"))
                .expect("the rooms' part");
            let lines: Vec<&str> = rooms.lines().collect();
            assert_eq!(lines[1], "• the room's name", "{platform}");
            assert!(lines.contains(&""), "{platform}: its paragraphs");
            assert!(
                !rooms.starts_with(' ') && lines.iter().all(|l| !l.starts_with(' ')),
                "{platform}: no indentation left"
            );
            // The web's errors are a part of their own; the app sends none.
            let errors = texts
                .iter()
                .find(|t| t.contains("error reports"))
                .expect("the errors' part");
            assert_eq!(errors.contains('•'), platform == "web", "{platform}");
        }
    }

    /// The generated files parse, when `xtask gen-credits` has run.
    #[test]
    fn generated_credits_parse() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/credits");
        for f in ["credits.json", "credits-desktop.json"] {
            let Ok(text) = std::fs::read_to_string(dir.join(f)) else {
                continue;
            };
            let c = parse(&text).unwrap_or_else(|e| panic!("{f}: {e}"));
            let r = c.rust.expect("its Rust libraries");
            assert!(!r.crates.is_empty() && !r.notices.is_empty());
            assert!(
                r.crates
                    .iter()
                    .flat_map(|k| &k.notices)
                    .all(|&i| i < r.notices.len())
            );
            // Each build's own: wasi-sdk's parts where they ship, the
            // decoder's notice beside its build's decoder; every font
            // with its notice; the MPL-2.0 libraries with their source.
            // Neither ships the Ruffle importer's fonts: the importer is
            // a plugin of its own, with its own notices.
            let desktop = f == "credits-desktop.json";
            let importer = c
                .code
                .iter()
                .filter(|k| k.name.contains("Ruffle importer"))
                .count();
            assert_eq!(importer, 0, "{f}");
            let wasi = c
                .video
                .components
                .iter()
                .any(|k| k.name.contains("wasi-sdk"));
            assert_eq!(wasi, !desktop, "{f}");
            assert_eq!(c.video.notices.contains("helper"), desktop, "{f}");
            assert!(
                c.fonts
                    .iter()
                    .all(|k| k.notice.contains("SIL OPEN FONT LICENSE")),
                "{f}"
            );
            assert!(c.fonts.iter().any(|k| k.title), "{f}");
            let mpl: Vec<&RustCrate> = r
                .crates
                .iter()
                .filter(|k| k.chosen.contains("MPL-2.0"))
                .collect();
            assert!(!mpl.is_empty(), "{f}");
            assert!(
                mpl.iter()
                    .all(|k| k.source_url.starts_with("https://crates.io/crates/")),
                "{f}"
            );
            // The roll's lines, each pointing at what it names.
            let roll = &c.roll;
            assert!(!roll.people.is_empty(), "{f}");
            assert_eq!(roll.songs.len(), c.songs.len(), "{f}");
            assert!(roll.songs.iter().all(|l| l.song < c.songs.len()));
            assert!(roll.noteskins.iter().all(|l| l.index < c.noteskins.len()));
            assert!(roll.marks.iter().all(|m| m.code < c.code.len()));
            assert!(
                roll.groups
                    .iter()
                    .flat_map(|g| &g.items)
                    .all(|&i| i < c.code.len())
            );
            assert!(
                c.songs
                    .iter()
                    .flat_map(|s| &s.charts)
                    .all(|k| k.author.is_empty() || !k.people.is_empty())
            );
        }
    }
}
