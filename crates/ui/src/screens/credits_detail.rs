//! The credits' pop-up (`docs/plans/credits.md`, 5.5, round CR1): an
//! entry's details over the paused roll, in a column of page blocks
//! that scrolls by hand ([`PageColumn`]), with levels inside: a row of
//! a list opens its thing in the same pop-up, the title showing the way
//! ("Libraries › serde"); Back goes up a level, then closes it. At most
//! two levels; a notice the records carry is alone on its level.
//!
//! What each level holds is [`level`], a function of the credits and a
//! key ("song:0", "group:6/crate:12"), so a test walks every level as the
//! pop-up shows it.

use std::cell::RefCell;
use std::rc::Rc;

use ddi_actor::Actor;
use ddi_l10n::UiText;
use ddi_l10n::msg::{common, pages as pm};

use super::credits::{
    AnnouncerCredit, CodeCredit, Credits, Details, PartCredit, SOURCE, privacy, terms,
};
use super::credits_roll::{
    CreditsCall, CreditsShell, CreditsSource, Entry, group_label, part_label, person_name,
    thanks_name, thanks_names, thanks_reason,
};
use super::data::Platform;
use super::dialog::{dialog_root, foot_button, shell};
use super::page::{Block, PageColumn, PageDoc, PageTitle};
use super::{Env, left};
use crate::look::{self, call};
use crate::nav::Focusable;
use crate::nav::MenuAction;
use crate::screen::{Cx, Handled, Input, Screen};

/// What a level shows: its title and its blocks.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub title: String,
    pub blocks: Vec<Block>,
}

/// The pop-up's levels as the roll's debug state shows them.
#[derive(Clone, Debug, Default)]
pub struct Levels {
    /// Each level's key ("song:0", "song:0/part:1").
    pub keys: Vec<String>,
    pub titles: Vec<String>,
    /// The level's rows' and buttons' ids.
    pub rows: Vec<String>,
    /// The level's links' addresses.
    pub links: Vec<String>,
    /// The level's items in order (`link:<url>`, `button:<id>`): its
    /// `Item<n>`.
    pub items: Vec<String>,
    /// The focused item's index.
    pub focus: Option<usize>,
}

/// A song's pop-up's button that goes to it in song select.
pub const GO_TO_SONG: &str = "go-to-song:";

fn data(text: impl AsRef<str>) -> String {
    UiText::data(text).into()
}

/// A commit's first ten characters.
fn short(commit: &str) -> &str {
    commit
        .char_indices()
        .nth(10)
        .map_or(commit, |(i, _)| &commit[..i])
}

/// Where a work's source is; at Advanced, its commit, folder and date.
fn source(url: &str, path: &str, commit: &str, retrieved: &str) -> Vec<Block> {
    let mut b = vec![Block::Link {
        label: pm::credits_source(url).into(),
        url: url.into(),
    }];
    if ddi_l10n::advanced() && !commit.is_empty() {
        b.push(Block::Muted(
            if retrieved.is_empty() {
                pm::credits_commit_folder(short(commit), path)
            } else {
                pm::credits_commit_folder_retrieved(short(commit), path, retrieved)
            }
            .into(),
        ));
    }
    b
}

/// A link each part to its licence, then one to where its source
/// declares it.
fn part_links(parts: &[PartCredit]) -> Vec<Block> {
    let mut b = Vec::new();
    for p in parts {
        let holders = p.holders.join(", ");
        let label = if p.part.is_empty() {
            format!("{holders} — {}", p.spdx)
        } else {
            format!("{}: {holders} — {}", p.part, p.spdx)
        };
        b.push(Block::Link {
            label: data(label),
            url: p.url.clone(),
        });
        if !p.declared.is_empty() {
            b.push(Block::Link {
                label: pm::credits_declared(&p.part, &p.declared).into(),
                url: p.declared.clone(),
            });
        }
    }
    b
}

/// What was changed, at both levels; what was left out, at Advanced.
fn changes(excluded: &[String], modifications: &[String]) -> Vec<Block> {
    let mut v = Vec::new();
    if ddi_l10n::advanced() && !excluded.is_empty() {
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

/// Copied code's entry: what it is, its holders, source, licence and
/// its notice.
fn code_blocks(k: &CodeCredit) -> Vec<Block> {
    let mut b = vec![Block::Text(data(&k.what))];
    let holders = k.holders.join("; ");
    b.push(Block::Muted(
        if ddi_l10n::advanced() && !k.commit.is_empty() {
            pm::credits_holders_commit(holders, short(&k.commit)).into()
        } else if !k.version.is_empty() {
            pm::credits_holders_version(holders, &k.version).into()
        } else {
            data(&holders)
        },
    ));
    if !k.source.is_empty() {
        b.push(Block::Link {
            label: pm::credits_source_link().into(),
            url: k.source.clone(),
        });
    }
    if k.licenses.is_empty() {
        b.push(Block::Link {
            label: data(&k.license),
            url: k.license_url.clone(),
        });
    } else {
        for l in &k.licenses {
            b.push(Block::Link {
                label: data(&l.name),
                url: l.url.clone(),
            });
        }
    }
    if !k.notice.is_empty() {
        b.push(Block::Mono(k.notice.clone()));
    }
    b
}

/// A voice made with a speech model: its language and what made it, the
/// model's page, and at Advanced the model's revision and the day.
fn voice_blocks(a: &AnnouncerCredit) -> Vec<Block> {
    let mut b = vec![
        Block::Text(data(format!("{}: {}", a.language, a.made_with))),
        Block::Link {
            label: pm::credits_model(&a.model_url).into(),
            url: a.model_url.clone(),
        },
    ];
    if ddi_l10n::advanced() {
        b.push(Block::Muted(
            if a.made.is_empty() {
                pm::credits_revision(short(&a.revision))
            } else {
                pm::credits_revision_made(short(&a.revision), &a.made)
            }
            .into(),
        ));
    }
    b
}

fn row(id: String, label: String) -> Block {
    Block::Action { id, label }
}

/// The families of a fonts line, in its order, each with its files.
fn families(c: &Credits, names: &[String]) -> Vec<(String, Vec<usize>)> {
    let mut out: Vec<(String, Vec<usize>)> =
        names.iter().map(|n| (n.clone(), Vec::new())).collect();
    for (i, f) in c.fonts.iter().enumerate() {
        // The longest name its family starts with ("Iosevka Term" for
        // "Iosevka Term Semibold").
        let best = out
            .iter()
            .enumerate()
            .filter(|(_, (n, _))| f.family.starts_with(n.as_str()))
            .max_by_key(|(_, (n, _))| n.len())
            .map(|(j, _)| j);
        if let Some(j) = best {
            out[j].1.push(i);
        }
    }
    out.retain(|(_, files)| !files.is_empty());
    out
}

/// The level of `key`: an entry's first level ("song:0"), or a thing of
/// it one level further ("song:0/part:1"). `None`: no such level.
pub fn level(c: &Credits, key: &str, platform: Platform) -> Option<Node> {
    let (first, second) = match key.split_once('/') {
        Some((a, b)) => (a, Some(b)),
        None => (key, None),
    };
    let (kind, index) = match first.split_once(':') {
        Some((k, i)) => (k, i.parse::<usize>().ok()?),
        None => (first, 0),
    };
    let r = &c.roll;
    let num = |s: &str, prefix: &str| s.strip_prefix(prefix)?.parse::<usize>().ok();
    // What the roll alone cannot show: its name, and that the details
    // are loading or absent (round CR1b).
    if c.details != Details::Here
        && let Some(title) = needs_details(r, kind, index, second)
    {
        return Some(Node {
            title,
            blocks: vec![missing(c.details)],
        });
    }
    match (kind, second) {
        ("person", None) => {
            let p = r.people.get(index)?;
            let mut b = Vec::new();
            if !p.link.is_empty() {
                b.push(Block::Link {
                    label: pm::credits_page(&p.link).into(),
                    url: p.link.clone(),
                });
            }
            b.push(Block::Subheading(pm::credits_works().into()));
            for (j, w) in p.works.iter().enumerate() {
                b.push(row(format!("{first}/work:{j}"), data(&w.name)));
            }
            Some(Node {
                title: person_name(&p.name, &p.latin),
                blocks: b,
            })
        }
        ("person", Some(s)) => {
            let w = r.people.get(index)?.works.get(num(s, "work:")?)?;
            let mut b = Vec::new();
            if w.kind == "announcer" && c.details != Details::Here {
                b.push(missing(c.details));
            }
            // A voice: what made it, at Advanced its revision.
            if w.kind == "announcer"
                && let Some(a) = c.announcers.iter().find(|a| a.name == w.name)
            {
                b.extend(voice_blocks(a));
            }
            b.extend(part_links(&w.parts));
            if !w.notice.is_empty() {
                b.push(Block::Mono(w.notice.clone()));
            }
            Some(Node {
                title: data(&w.name),
                blocks: b,
            })
        }
        ("song", None) => {
            let s = c.songs.get(index)?;
            let line = r.songs.iter().find(|l| l.song == index);
            let mut b = vec![Block::Text(data(format!("{} — {}", s.title, s.artist)))];
            b.extend(source(
                &s.source_url,
                &s.source_path,
                &s.source_commit,
                &s.retrieved,
            ));
            for (j, p) in s.parts.iter().enumerate() {
                let people = line
                    .and_then(|l| l.parts.iter().find(|x| x.part == p.part))
                    .map_or_else(|| p.holders.join(" · "), |x| x.people.join(" · "));
                b.push(row(
                    format!("{first}/part:{j}"),
                    pm::credits_part_row(part_label(&p.part), data(people), data(&p.spdx)).into(),
                ));
            }
            b.extend(changes(&s.excluded, &s.modifications));
            if !s.id.is_empty() {
                b.push(Block::Gap);
                b.push(Block::Button {
                    id: format!("{GO_TO_SONG}{index}"),
                    label: pm::credits_go_to_song().into(),
                    primary: false,
                });
            }
            Some(Node {
                title: data(&s.title),
                blocks: b,
            })
        }
        ("song", Some(sub)) => {
            let s = c.songs.get(index)?;
            let p = s.parts.get(num(sub, "part:")?)?;
            let mut b = vec![Block::Text(data(p.holders.join(" · ")))];
            if p.part == "charts" {
                for ch in &s.charts {
                    let Some(d) = ddi_chart::Difficulty::from_name(&ch.difficulty) else {
                        continue;
                    };
                    let chart = super::prompt::chart_line(d, ch.meter, &ch.layout);
                    let who = if ch.people.is_empty() {
                        ch.author.clone()
                    } else {
                        ch.people.join(" · ")
                    };
                    if who.is_empty() {
                        continue;
                    }
                    b.push(Block::Muted(
                        pm::credits_chart_people(chart, data(who)).into(),
                    ));
                }
            }
            b.extend(part_links(std::slice::from_ref(p)));
            Some(Node {
                title: pm::credits_level(data(&s.title), part_label(&p.part)).into(),
                blocks: b,
            })
        }
        ("skin", None) => {
            let line = r.noteskins.get(index)?;
            let k = c.noteskins.get(line.index)?;
            let mut b = vec![Block::Text(data(&k.author))];
            b.extend(source(
                &k.source_url,
                &k.source_path,
                &k.source_commit,
                &k.retrieved,
            ));
            b.extend(part_links(&k.parts));
            b.extend(changes(&k.excluded, &k.modifications));
            Some(Node {
                title: data(&k.name),
                blocks: b,
            })
        }
        ("reading", None) => {
            let line = r.readings.get(index)?;
            let a = c.announcers.get(line.index)?;
            let t = a.trained_on.get(line.trained)?;
            let mut b = vec![
                Block::Text(data(&t.what)),
                Block::Muted(data(format!("{} · {}", a.name, a.made_with))),
                Block::Link {
                    label: pm::credits_learned_from(
                        &t.voice,
                        &t.what,
                        t.holders.join(", "),
                        &t.spdx,
                    )
                    .into(),
                    url: t.url.clone(),
                },
            ];
            if !t.license_url.is_empty() {
                b.push(Block::Link {
                    label: data(&t.spdx),
                    url: t.license_url.clone(),
                });
            }
            Some(Node {
                title: data(t.holders.join(", ")),
                blocks: b,
            })
        }
        ("group", sub) => group(c, index, first, sub, platform),
        ("mark", None) => {
            let m = r.marks.get(index)?;
            let k = c.code.get(m.code)?;
            let mut b = vec![Block::Text(data(&m.line))];
            b.extend(code_blocks(k));
            Some(Node {
                title: data(&k.name),
                blocks: b,
            })
        }
        ("game", None) => {
            let mut b = vec![Block::Link {
                label: pm::credits_source(SOURCE).into(),
                url: SOURCE.into(),
            }];
            b.push(Block::Muted(data(r.game_holders.join(", "))));
            if !r.game_notice.is_empty() {
                b.push(Block::Mono(r.game_notice.clone()));
            }
            Some(Node {
                title: pm::credits_roll_source_code().into(),
                blocks: b,
            })
        }
        // A name of Special thanks: why, and their page (round CR1d).
        ("thanks", None) => {
            let (g, n) = thanks_names(r).nth(index)?;
            let mut b = Vec::new();
            if let Some(reason) = thanks_reason(&g.reason) {
                b.push(Block::Text(reason));
            }
            if !n.link.is_empty() {
                b.push(Block::Link {
                    label: pm::credits_page(&n.link).into(),
                    url: n.link.clone(),
                });
            }
            Some(Node {
                title: thanks_name(n),
                blocks: b,
            })
        }
        ("privacy", None) => fold_node(privacy(platform.l10n())),
        ("terms", None) => fold_node(terms(platform.l10n())),
        _ => None,
    }
}

/// An entry's title where its level needs the details (`None`: the
/// roll alone shows it).
fn needs_details(
    r: &ddi_library::credits::Roll,
    kind: &str,
    index: usize,
    second: Option<&str>,
) -> Option<String> {
    match kind {
        "song" => {
            let t = &r.songs.iter().find(|l| l.song == index)?.title;
            Some(data(t))
        }
        "skin" => Some(data(&r.noteskins.get(index)?.name)),
        "reading" => Some(data(r.readings.get(index)?.people.join(", "))),
        "mark" => Some(data(&r.marks.get(index)?.line)),
        "group" => {
            let g = r.groups.get(index)?;
            match (g.group.as_str(), second) {
                ("tools" | "speech" | "assistants", None) => None,
                _ => Some(group_label(&g.group)),
            }
        }
        _ => None,
    }
}

/// The plain words for details loading or absent.
fn missing(details: Details) -> Block {
    Block::Muted(
        match details {
            Details::Loading => pm::credits_loading(),
            _ => pm::credits_details_absent(),
        }
        .into(),
    )
}

fn fold_node(b: Block) -> Option<Node> {
    match b {
        Block::Fold { label, body, .. } => Some(Node {
            title: label,
            blocks: body,
        }),
        _ => None,
    }
}

/// A line of "Built with".
fn group(
    c: &Credits,
    index: usize,
    first: &str,
    sub: Option<&str>,
    platform: Platform,
) -> Option<Node> {
    let g = c.roll.groups.get(index)?;
    let label = group_label(&g.group);
    let path = |to: &str| -> String { pm::credits_level(label.clone(), data(to)).into() };
    let num = |s: &str, prefix: &str| s.strip_prefix(prefix)?.parse::<usize>().ok();
    match (g.group.as_str(), sub) {
        ("fonts", None) => {
            let mut b = Vec::new();
            for (j, (name, files)) in families(c, &g.names).iter().enumerate() {
                let f = &c.fonts[files[0]];
                b.push(row(
                    format!("{first}/font:{j}"),
                    data(format!("{name} — {} — {}", f.holders, f.spdx)),
                ));
            }
            Some(Node {
                title: label,
                blocks: b,
            })
        }
        ("fonts", Some(s)) => {
            let fams = families(c, &g.names);
            let (name, files) = fams.get(num(s, "font:")?)?;
            let f = &c.fonts[files[0]];
            let names: Vec<&str> = files.iter().map(|&i| c.fonts[i].file.as_str()).collect();
            let mut b = vec![
                Block::Text(data(&f.holders)),
                Block::Muted(pm::credits_files(data(names.join(", "))).into()),
            ];
            if files.iter().any(|&i| c.fonts[i].title) {
                b.push(Block::Muted(pm::credits_font_title().into()));
            }
            // Each file's source (a family's weights may come from
            // several).
            let mut sources: Vec<&str> = Vec::new();
            for &i in files {
                let f = &c.fonts[i];
                if !f.source.is_empty() && !sources.contains(&f.source.as_str()) {
                    sources.push(&f.source);
                    b.push(Block::Link {
                        label: if files.len() > 1 {
                            pm::credits_source(f.source.rsplit('/').next().unwrap_or(&f.source))
                                .into()
                        } else {
                            pm::credits_source_link().into()
                        },
                        url: f.source.clone(),
                    });
                }
            }
            if !f.license_url.is_empty() {
                b.push(Block::Link {
                    label: pm::credits_license_link().into(),
                    url: f.license_url.clone(),
                });
            }
            if ddi_l10n::advanced() {
                let mut seen: Vec<&str> = Vec::new();
                for &i in files {
                    let m = c.fonts[i].modified.as_str();
                    if !m.is_empty() && !seen.contains(&m) {
                        seen.push(m);
                        b.push(Block::Muted(pm::credits_modified(m).into()));
                    }
                }
            }
            // Each notice of the family once: its files' are mostly the
            // same (Dosis's two, the title's record and the closing
            // line's cut, each carry their own, round CR1d).
            let mut notices: Vec<&str> = Vec::new();
            for &i in files {
                let n = c.fonts[i].notice.as_str();
                if !n.is_empty() && !notices.contains(&n) {
                    notices.push(n);
                    b.push(Block::Mono(n.to_string()));
                }
            }
            Some(Node {
                title: path(name),
                blocks: b,
            })
        }
        ("video", None) => {
            let v = &c.video;
            let configure = match platform {
                Platform::Desktop if !v.native_configure.is_empty() => &v.native_configure,
                _ => &v.configure,
            };
            let tarball = v.tarball.rsplit('/').next().unwrap_or(&v.tarball);
            let p = platform.l10n();
            let mut b = vec![
                Block::Text(
                    pm::credits_video_about(p, &v.name, &v.version, &v.spdx, &v.tarball_sha256)
                        .into(),
                ),
                Block::Link {
                    label: data(format!("{} {}", v.name, v.version)),
                    url: v.homepage.clone(),
                },
                Block::Link {
                    label: pm::credits_video_source(tarball).into(),
                    url: v.tarball.clone(),
                },
                Block::Link {
                    label: pm::credits_video_release().into(),
                    url: v.tarball_url.clone(),
                },
                Block::Link {
                    label: pm::credits_video_tag().into(),
                    url: v.source_url.clone(),
                },
            ];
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
            b.push(Block::Muted(pm::credits_video_licenses_where(p).into()));
            if ddi_l10n::advanced() {
                b.push(Block::Subheading(pm::credits_configure().into()));
                b.push(Block::Mono(configure.join("\n")));
            }
            Some(Node {
                title: label,
                blocks: b,
            })
        }
        ("code" | "importer" | "emoji" | "hand", None) => {
            if let [only] = g.items.as_slice() {
                let k = c.code.get(*only)?;
                return Some(Node {
                    title: label,
                    blocks: code_blocks(k),
                });
            }
            let b = g
                .items
                .iter()
                .enumerate()
                .filter_map(|(j, &i)| {
                    let k = c.code.get(i)?;
                    let licence = if k.licenses.is_empty() {
                        k.license.clone()
                    } else {
                        k.licenses
                            .iter()
                            .map(|l| l.name.as_str())
                            .collect::<Vec<_>>()
                            .join(" · ")
                    };
                    Some(row(
                        format!("{first}/item:{j}"),
                        data(format!("{} — {licence}", k.name)),
                    ))
                })
                .collect();
            Some(Node {
                title: label,
                blocks: b,
            })
        }
        ("code" | "importer" | "emoji" | "hand", Some(s)) => {
            let k = c.code.get(*g.items.get(num(s, "item:")?)?)?;
            Some(Node {
                title: path(&k.name),
                blocks: code_blocks(k),
            })
        }
        ("libraries", None) => {
            // The list first (round CR1b); where the MPL-2.0 libraries'
            // source is, its first row, one level further.
            let mut b = Vec::new();
            if let Some(r) = &c.rust {
                b.push(Block::Text(
                    pm::credits_rust_about(platform.l10n(), r.crates.len()).into(),
                ));
                if r.crates.iter().any(|k| !k.source_url.is_empty()) {
                    b.push(row(format!("{first}/mpl"), pm::credits_mpl_source().into()));
                }
            }
            if let Some(s) = &c.rust_std {
                b.push(row(
                    format!("{first}/std"),
                    data(format!("{} — {}", s.name, s.license)),
                ));
            }
            if let Some(r) = &c.rust {
                for (j, k) in r.crates.iter().enumerate() {
                    let licence = if k.chosen == k.license || k.chosen.is_empty() {
                        k.license.clone()
                    } else {
                        format!("{} ({})", k.license, k.chosen)
                    };
                    b.push(row(
                        format!("{first}/crate:{j}"),
                        data(format!("{} {} — {licence}", k.name, k.version)),
                    ));
                }
            }
            Some(Node {
                title: label,
                blocks: b,
            })
        }
        ("libraries", Some("mpl")) => {
            let r = c.rust.as_ref()?;
            let sourced: Vec<_> = r
                .crates
                .iter()
                .filter(|k| !k.source_url.is_empty())
                .collect();
            if sourced.is_empty() {
                return None;
            }
            let mut b = vec![Block::Text(pm::credits_rust_source().into())];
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
            Some(Node {
                title: path(&String::from(pm::credits_mpl_source())),
                blocks: b,
            })
        }
        ("libraries", Some("std")) => {
            let s = c.rust_std.as_ref()?;
            Some(Node {
                title: path(&s.name),
                blocks: vec![
                    Block::Text(data(format!("{} — {}", s.version, s.license))),
                    Block::Link {
                        label: pm::credits_source_link().into(),
                        url: s.source.clone(),
                    },
                    Block::Mono(s.notice.clone()),
                ],
            })
        }
        ("libraries", Some(s)) => {
            let r = c.rust.as_ref()?;
            let k = r.crates.get(num(s, "crate:")?)?;
            let mut b = vec![Block::Text(data(format!("{} — {}", k.version, k.license)))];
            if !k.chosen.is_empty() && k.chosen != k.license {
                b.push(Block::Muted(data(&k.chosen)));
            }
            if !k.source_url.is_empty() {
                b.push(Block::Link {
                    label: pm::credits_source_link().into(),
                    url: k.source_url.clone(),
                });
            }
            if !k.repository.is_empty() {
                b.push(Block::Link {
                    label: pm::credits_repository(&k.repository).into(),
                    url: k.repository.clone(),
                });
            }
            // Its notices: one, but for a few crates that ship two
            // licences' texts.
            for &n in &k.notices {
                if let Some(n) = r.notices.get(n) {
                    b.push(Block::Mono(n.text.clone()));
                }
            }
            Some(Node {
                title: path(&k.name),
                blocks: b,
            })
        }
        ("tools", None) => {
            let mut b = Vec::new();
            for t in c.roll.tools.iter().filter(|t| !t.assistant) {
                b.push(Block::Subheading(data(&t.name)));
                b.push(Block::Text(data(&t.made)));
                if !t.link.is_empty() {
                    b.push(Block::Link {
                        label: data(&t.link),
                        url: t.link.clone(),
                    });
                }
            }
            Some(Node {
                title: label,
                blocks: b,
            })
        }
        ("speech", None) => {
            let mut b = vec![Block::Text(pm::credits_speech_about().into())];
            for m in &c.roll.models {
                b.push(Block::Subheading(data(&m.name)));
                b.push(Block::Muted(
                    pm::credits_voices(data(m.made.join(" · "))).into(),
                ));
                if !m.link.is_empty() {
                    b.push(Block::Link {
                        label: data(&m.link),
                        url: m.link.clone(),
                    });
                }
            }
            // Each voice made with a model: what made it and the licence
            // it is released under, here whether or not a person lists it
            // among their works. The licence alone, by name: a voice a
            // model made is nobody's credit (the maintainer, 2026-12-13).
            for a in c.announcers.iter().filter(|a| !a.made_with.is_empty()) {
                b.push(Block::Subheading(data(&a.name)));
                b.extend(voice_blocks(a));
                for p in &a.parts {
                    b.push(Block::Link {
                        label: data(&p.spdx),
                        url: p.url.clone(),
                    });
                }
            }
            Some(Node {
                title: label,
                blocks: b,
            })
        }
        ("assistants", None) => {
            let names: Vec<&str> = c
                .roll
                .tools
                .iter()
                .filter(|t| t.assistant)
                .map(|t| t.name.as_str())
                .collect();
            Some(Node {
                title: label,
                blocks: vec![
                    Block::Subheading(data(names.join(" · "))),
                    Block::Text(pm::credits_assistants_about().into()),
                    Block::Text(pm::credits_assistants_artwork().into()),
                ],
            })
        }
        _ => None,
    }
}

/// Every level's key the credits' entries open, first levels and the
/// levels their rows open (a test's walk).
pub fn every_key(c: &Credits, platform: Platform) -> Vec<String> {
    let mut out = Vec::new();
    for e in super::credits_roll::entries(&c.roll) {
        let key = e.key();
        let Some(n) = level(c, &key, platform) else {
            continue;
        };
        out.push(key);
        for id in rows_of(&n.blocks) {
            if level(c, &id, platform).is_some() {
                out.push(id);
            }
        }
    }
    out
}

/// The ids a level's rows and buttons open, in order.
pub fn rows_of(blocks: &[Block]) -> Vec<String> {
    let mut v = Vec::new();
    for b in blocks {
        match b {
            Block::Action { id, .. } | Block::Button { id, .. } => v.push(id.clone()),
            Block::Fold { body, .. } | Block::Zone { body, .. } => v.extend(rows_of(body)),
            Block::Columns { left, right } => {
                v.extend(rows_of(left));
                v.extend(rows_of(right));
            }
            Block::Actions(a) => v.extend(a.iter().map(|a| a.id.clone())),
            Block::Entry { actions, .. } => v.extend(actions.iter().map(|a| a.id.clone())),
            _ => {}
        }
    }
    v
}

struct Level {
    key: String,
    title: String,
    column: PageColumn,
}

pub struct CreditDialog {
    env: Env,
    /// The credits it shows, and where newer ones come (the details
    /// coming in while it is open).
    credits: Rc<Credits>,
    source: CreditsSource,
    shell: CreditsShell,
    levels: Vec<Level>,
    shared: Rc<RefCell<Levels>>,
    screen: [f32; 2],
    scale: f32,
    /// A level just came in, from the right (or went, from the left).
    slide: Option<f32>,
}

impl CreditDialog {
    pub fn new(
        env: Env,
        source: CreditsSource,
        entry: &Entry,
        shell: CreditsShell,
    ) -> CreditDialog {
        let credits = source.borrow().clone();
        let mut d = CreditDialog {
            env,
            credits,
            source,
            shell,
            levels: Vec::new(),
            shared: Rc::default(),
            screen: super::DESIGN,
            scale: 1.0,
            slide: None,
        };
        d.push(&entry.key());
        d
    }

    /// The levels as the debug state shows them.
    pub fn levels(&self) -> Rc<RefCell<Levels>> {
        self.shared.clone()
    }

    /// The dialog's panel: `[x, y, w, h]`.
    fn panel(&self) -> [f32; 4] {
        let [sw, sh] = self.screen;
        let w = 720.0_f32.min(sw - 32.0);
        let h = (sh - 96.0).max(240.0).min(sh - 16.0);
        [(sw - w) / 2.0, (sh - h) / 2.0, w, h]
    }

    fn column_place(&self) -> [f32; 4] {
        let [x, y, w, h] = self.panel();
        [x + 24.0, y + 56.0, w - 48.0 - 14.0, h - 56.0 - 56.0]
    }

    fn push(&mut self, key: &str) -> bool {
        let Some(node) = level(&self.credits, key, self.env.platform) else {
            return false;
        };
        let title = node.title;
        let doc = PageDoc {
            title: PageTitle::new(UiText::data(&title), UiText::data(&title)),
            blocks: node.blocks,
        };
        let column = PageColumn::new(self.env.clone(), doc, self.column_place());
        self.levels.push(Level {
            key: key.to_string(),
            title,
            column,
        });
        self.publish();
        true
    }

    fn publish(&self) {
        let mut s = self.shared.borrow_mut();
        s.keys = self.levels.iter().map(|l| l.key.clone()).collect();
        s.titles = self.levels.iter().map(|l| l.title.clone()).collect();
        let (rows, links) = self
            .levels
            .last()
            .map(|l| (l.column.buttons(), l.column.links()))
            .unwrap_or_default();
        s.rows = rows;
        s.links = links;
        s.items = self
            .levels
            .last()
            .map(|l| l.column.item_keys())
            .unwrap_or_default();
        s.focus = self.levels.last().and_then(|l| l.column.focus());
    }

    fn tree(&mut self, cx: &mut Cx) -> Actor {
        let env = self.env.clone();
        let [x, y, w, h] = self.panel();
        let title = self
            .levels
            .last()
            .map(|l| l.title.clone())
            .unwrap_or_default();
        let (mut c, _) = shell(&env, self.screen, [w, h], &title);
        c.retain(|a| a.name != "Title");
        // The roll's lines never show through the panel: a ground of the
        // screen's own under it (a licence's text is read here).
        let mut ground = crate::look::quad("PanelGround", [w, h], env.color("Ground"));
        call(&mut ground, "cornerradius", &[12.0]);
        call(&mut ground, "xy", &[x + w / 2.0, y + h / 2.0]);
        c.insert(1, ground);
        let up = self.levels.len() > 1;
        let tx = if up { x + 64.0 } else { x + 24.0 };
        let mut t = env.text("Title", &title, 18.0, 700, "Text");
        look::ellipsized(&mut t, x + w - 24.0 - tx);
        c.push(left(t, tx, y + 30.0));
        if up {
            c.push(super::back_button(&env, [32.0, 32.0], [x + 40.0, y + 30.0]));
        }
        if let Some(l) = self.levels.last_mut() {
            c.extend(l.column.actors(cx));
        }
        c.push(foot_button(
            &env,
            "Close",
            &String::from(common::close()),
            [x, y, w, h],
        ));
        let mut root = dialog_root(c);
        if self.scale != 1.0 {
            call(&mut root, "zoom", &[self.scale]);
        }
        root
    }

    /// The level shown again, sliding in from `from` (-1 the left, 1
    /// the right), at once under reduced motion.
    fn show_level(&mut self, from: f32, root: &mut Actor, cx: &mut Cx) {
        *root = self.tree(cx);
        root.finish_tweening();
        if !self.env.reduced() {
            let dx = self.env.metric("Motion.Slide.X", 48.0) * from;
            let t = self.env.metric("Motion.Screen", 0.2);
            for name in ["Column", "Column.Bar"] {
                if let Some(a) = crate::hit::find_mut(root, name) {
                    look::command_of(
                        a,
                        "Level.In",
                        &format!(
                            "diffusealpha,0;addx,{dx};decelerate,{t};diffusealpha,1;addx,{}",
                            -dx
                        ),
                    );
                    crate::widgets::play(a, "Level.In");
                }
            }
        }
        self.slide = Some(from);
        self.publish();
        cx.focus("Column");
        if let Some(l) = self.levels.last_mut() {
            l.column.focus_first(root);
        }
    }

    fn up(&mut self, root: &mut Actor, cx: &mut Cx) {
        if self.levels.len() > 1 {
            self.levels.pop();
            self.show_level(-1.0, root, cx);
        } else {
            cx.close(true);
        }
    }

    fn pressed(&mut self, id: String, root: &mut Actor, cx: &mut Cx) {
        if let Some(i) = id
            .strip_prefix(GO_TO_SONG)
            .and_then(|i| i.parse::<usize>().ok())
        {
            if let Some(s) = self.credits.songs.get(i) {
                let style = s
                    .charts
                    .first()
                    .map_or_else(|| "dance-single".to_string(), |c| c.layout.clone());
                (self.shell)(
                    CreditsCall::GoToSong {
                        song: s.id.clone(),
                        chart: 0,
                        style,
                    },
                    cx,
                );
            }
            return;
        }
        if self.levels.len() < 2 && self.push(&id) {
            self.show_level(1.0, root, cx);
        }
    }
}

impl Screen for CreditDialog {
    fn name(&self) -> &str {
        "credit"
    }

    fn presentation(&self) -> Option<crate::look::Presentation<'_>> {
        Some(self.env.presentation())
    }

    fn back_steps(&self) -> usize {
        self.levels.len().saturating_sub(1)
    }

    fn first_focus(&self) -> Option<String> {
        Some(
            if self.levels.last().is_some_and(|l| l.column.items() > 0) {
                "Column".into()
            } else {
                "Close".into()
            },
        )
    }

    fn active_element(&self, focused: Option<&str>) -> Option<String> {
        match focused {
            Some("Column") => self
                .levels
                .last()
                .and_then(|l| l.column.focus())
                .map(|i| format!("Item{i}")),
            f => f.map(str::to_owned),
        }
    }

    fn focusables(&self) -> Vec<Focusable> {
        let mut v = Vec::new();
        if self.levels.len() > 1 {
            v.push(Focusable::new("Back"));
        }
        v.push(Focusable::new_list("Column"));
        v.push(Focusable::new("Close"));
        v
    }

    fn build(&mut self, cx: &mut Cx) -> Actor {
        let (screen, scale) = super::narrow_fit(&self.env, cx.viewport().screen);
        if screen != self.screen {
            self.screen = screen;
            let place = self.column_place();
            for l in &mut self.levels {
                l.column.place(place);
            }
        }
        self.scale = scale;
        let root = self.tree(cx);
        self.publish();
        root
    }

    fn update(&mut self, _dt: f32, root: &mut Actor, cx: &mut Cx) {
        let focus = self.levels.last().and_then(|l| l.column.focus());
        if self.shared.borrow().focus != focus {
            self.publish();
        }
        let fresh = self.source.borrow().clone();
        if !Rc::ptr_eq(&fresh, &self.credits) {
            // The details came (or are absent again): every level shown
            // anew, where it still is.
            self.credits = fresh;
            let keys: Vec<String> = self.levels.drain(..).map(|l| l.key).collect();
            for k in keys {
                if !self.push(&k) {
                    break;
                }
            }
            *root = self.build(cx);
            root.finish_tweening();
            if cx.focused() == Some("Column")
                && let Some(l) = self.levels.last_mut()
            {
                l.column.focus_first(root);
            }
            return;
        }
        let (screen, _) = super::narrow_fit(&self.env, cx.viewport().screen);
        if screen != self.screen {
            *root = self.build(cx);
            root.finish_tweening();
        }
    }

    fn input(&mut self, input: &Input, root: &mut Actor, cx: &mut Cx) -> Handled {
        match input {
            Input::Menu {
                action: MenuAction::Back,
                ..
            } => {
                self.up(root, cx);
                return Handled::Yes;
            }
            Input::Activate { name } if name == "Close" => {
                cx.close(true);
                return Handled::Yes;
            }
            Input::Activate { name } if name == "Back" => {
                self.up(root, cx);
                return Handled::Yes;
            }
            Input::Outside => {
                cx.close(true);
                return Handled::Yes;
            }
            Input::Focus { to, .. } if to.as_deref() == Some("Column") => {
                if let Some(l) = self.levels.last_mut() {
                    l.column.focus_first(root);
                }
            }
            Input::Focus { from, .. } if from.as_deref() == Some("Column") => {
                if let Some(l) = self.levels.last_mut() {
                    l.column.unfocus(root);
                }
            }
            _ => {}
        }
        let Some(l) = self.levels.last_mut() else {
            return Handled::No;
        };
        let handled = l.column.input(input, root, cx);
        if let Some(id) = l.column.take_pressed() {
            self.pressed(id, root, cx);
        }
        self.publish();
        handled
    }
}

#[cfg(test)]
#[path = "credits_detail_tests.rs"]
mod tests;
