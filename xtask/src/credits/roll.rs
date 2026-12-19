//! The roll's lines (plan `credits`, stage 1, round CR1,
//! 2026-12-12): who and what the Credits screen's roll names, made here
//! from the records so that the screen invents nothing. Reads
//! `credits/people.toml` (the people, and the spellings that are one
//! person), `credits/tools.toml` (the tools whose output ships, and the
//! coding assistants) and `credits/thanks.toml` ("Special thanks", round
//! CR1d), and checks them against every record (4.4's checks).

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};
use ddi_library::credits::{
    AnnouncerCredit, CodeCredit, FontCredit, GroupLine, MarkLine, ModelCredit, PartCredit,
    PersonCredit, Roll, RollPart, SkinCredit, SongCredit, StdCredit, ThanksGroup, ThanksName,
    ToolCredit, VideoCredit, WorkCredit, WorkLine,
};
use serde::Deserialize;

/// `credits/people.toml`.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct People {
    #[serde(default)]
    person: Vec<Person>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Person {
    id: String,
    name: String,
    #[serde(default)]
    latin: String,
    #[serde(default)]
    link: String,
    /// What they made for the game: tier (a) where there is any.
    #[serde(default)]
    works: Vec<String>,
    /// The other strings the records write for them.
    #[serde(default)]
    also: Vec<String>,
    /// A name to show in place of every spelling.
    #[serde(default)]
    credit_as: String,
    /// The licensor asked to be left out (CC BY 4.0 section 3(a)(3)).
    #[serde(default)]
    omit: bool,
    #[serde(default)]
    roles: Vec<String>,
}

/// The roles a person may be given (plan `credits`, 4.5).
const ROLES: [&str; 7] = [
    "music",
    "voice",
    "charts",
    "art",
    "code",
    "translation",
    "testing",
];

/// `credits/tools.toml`.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Tools {
    #[serde(default)]
    tool: Vec<Tool>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Tool {
    name: String,
    made: String,
    #[serde(default)]
    link: String,
    courtesy: bool,
    #[serde(default)]
    assistant: bool,
    /// Refused: a courtesy entry carries no licence text.
    #[serde(default)]
    notice: Option<String>,
    #[serde(default)]
    platforms: Vec<String>,
}

/// Whether an entry of `THIRD_PARTY.toml` of this kind has a tier
/// (plan `credits`, 4.1): every kind it may have is a project or
/// a collection the game takes from, tier (c), "Built with"; none other is
/// known.
pub(super) fn has_tier(kind: &str) -> bool {
    matches!(
        kind,
        "code" | "data" | "art" | "font" | "model" | "mark" | "library"
    )
}

/// The groups of "Built with" an entry of `THIRD_PARTY.toml` is named on.
const GROUPS: [&str; 5] = ["code", "importer", "emoji", "hand", "mark"];

/// Checks an entry's kind and group.
pub(super) fn check_entry(what: &str, kind: &str, group: &str, trademark: &str) -> Result<()> {
    if !has_tier(kind) {
        bail!(
            "{what}: kind {kind:?} has no tier; one of code, data, art, font, model, mark, library"
        );
    }
    if !GROUPS.contains(&group) {
        bail!("{what}: group {group:?} is none of {GROUPS:?}");
    }
    if (kind == "mark") != !trademark.is_empty() {
        bail!("{what}: a mark, and only a mark, carries its trademark line");
    }
    Ok(())
}

/// An obliged entry carries what its licence asks: its notice and its
/// licence's page.
pub(super) fn check_obliged(c: &CodeCredit) -> Result<()> {
    if c.obliged && (c.notice.trim().is_empty() || c.license_url.is_empty()) {
        bail!(
            "THIRD_PARTY.toml: {}: its licence asks for a notice and a link",
            c.name
        );
    }
    Ok(())
}

pub(super) fn read_people(root: &Path) -> Result<People> {
    let path = root.join("credits/people.toml");
    parse_people(&fs::read_to_string(&path).context("reading credits/people.toml")?)
}

pub(super) fn parse_people(text: &str) -> Result<People> {
    let p: People = toml::from_str(text).context("parsing credits/people.toml")?;
    let mut ids = BTreeSet::new();
    for person in &p.person {
        if !ids.insert(person.id.clone()) {
            bail!("credits/people.toml: {} twice", person.id);
        }
        for r in &person.roles {
            if !ROLES.contains(&r.as_str()) {
                bail!(
                    "credits/people.toml: {}: role {r:?} is none of {ROLES:?}",
                    person.id
                );
            }
        }
    }
    Ok(p)
}

impl Tools {
    /// Each tool's name, what it made and its link (not the assistants).
    pub(super) fn tool_names(&self) -> Vec<(&str, &str, &str)> {
        self.tool
            .iter()
            .filter(|t| !t.assistant)
            .map(|t| (t.name.as_str(), t.made.as_str(), t.link.as_str()))
            .collect()
    }

    pub(super) fn assistant_names(&self) -> Vec<&str> {
        self.tool
            .iter()
            .filter(|t| t.assistant)
            .map(|t| t.name.as_str())
            .collect()
    }
}

pub(super) fn read_tools(root: &Path) -> Result<Tools> {
    let path = root.join("credits/tools.toml");
    parse_tools(&fs::read_to_string(&path).context("reading credits/tools.toml")?)
}

pub(super) fn parse_tools(text: &str) -> Result<Tools> {
    let t: Tools = toml::from_str(text).context("parsing credits/tools.toml")?;
    for tool in &t.tool {
        let what = format!("credits/tools.toml: {}", tool.name);
        if !tool.courtesy {
            bail!("{what}: a tool is credited by courtesy (courtesy = true)");
        }
        if tool.notice.is_some() {
            bail!("{what}: a courtesy entry carries no licence text");
        }
        if !tool.assistant && tool.made.trim().is_empty() {
            bail!("{what}: what it made in the game is not said");
        }
        super::check_platforms(&what, &tool.platforms)?;
    }
    Ok(t)
}

/// `credits/thanks.toml`.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Thanks {
    #[serde(default)]
    group: Vec<Group>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Group {
    #[serde(default)]
    reason: String,
    #[serde(default)]
    name: Vec<Thanked>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Thanked {
    name: String,
    #[serde(default)]
    link: String,
    #[serde(default)]
    chat: bool,
    #[serde(default)]
    key: String,
}

/// The reasons a group may be thanked for, each a message of the screen's
/// (`pages-credits-thanks-<reason>`).
pub(super) const REASONS: [&str; 1] = ["livestreams"];

pub(super) fn read_thanks(root: &Path) -> Result<Vec<ThanksGroup>> {
    let path = root.join("credits/thanks.toml");
    let groups = parse_thanks(&fs::read_to_string(&path).context("reading credits/thanks.toml")?)?;
    // A name's key names a message every language has: English's first.
    let english = fs::read_to_string(root.join("locales/en/pages.ftl"))
        .context("reading locales/en/pages.ftl")?;
    for n in groups.iter().flat_map(|g| &g.names) {
        let id = format!("pages-credits-thanks-name-{}", n.key);
        if !n.key.is_empty() && !english.lines().any(|l| l.starts_with(&format!("{id} ="))) {
            bail!(
                "credits/thanks.toml: {}: key {:?} needs the message {id} in locales/en/pages.ftl",
                n.name,
                n.key
            );
        }
    }
    Ok(groups)
}

/// "Special thanks" as the roll carries it: every group with names, a
/// reason among [`REASONS`] or none, a link on `https` or none.
pub(super) fn parse_thanks(text: &str) -> Result<Vec<ThanksGroup>> {
    let t: Thanks = toml::from_str(text).context("parsing credits/thanks.toml")?;
    t.group
        .into_iter()
        .enumerate()
        .map(|(i, g)| {
            let what = format!("credits/thanks.toml: group {}", i + 1);
            if g.name.is_empty() {
                bail!("{what}: names nobody");
            }
            if !g.reason.is_empty() && !REASONS.contains(&g.reason.as_str()) {
                bail!("{what}: reason {:?} is none of {REASONS:?}", g.reason);
            }
            let names = g
                .name
                .into_iter()
                .map(|n| {
                    if n.name.trim().is_empty() {
                        bail!("{what}: a name is empty");
                    }
                    if !n.link.is_empty() && !n.link.starts_with("https://") {
                        bail!("{what}: {}: a link is an https address", n.name);
                    }
                    if !n
                        .key
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
                    {
                        bail!(
                            "{what}: {}: a key is lowercase letters, digits and hyphens",
                            n.name
                        );
                    }
                    Ok(ThanksName {
                        name: n.name,
                        link: n.link,
                        chat: n.chat,
                        key: n.key,
                    })
                })
                .collect::<Result<Vec<_>>>()?;
            Ok(ThanksGroup {
                names,
                reason: g.reason,
            })
        })
        .collect()
}

/// A record's string as the roll shows it: the person it means (their
/// `credit_as`, else their `name`), several where it names several, none
/// where they asked to be left out; else the string itself.
struct Names<'a> {
    people: &'a [Person],
}

impl Names<'_> {
    fn of(&self, s: &str) -> Vec<String> {
        let s = s.trim();
        let mut found: Vec<&Person> = self
            .people
            .iter()
            .filter(|p| p.name == s || p.also.iter().any(|a| a == s))
            .collect();
        if found.is_empty() {
            return vec![s.to_string()];
        }
        found.retain(|p| !p.omit);
        found
            .into_iter()
            .map(|p| {
                if p.credit_as.is_empty() {
                    p.name.clone()
                } else {
                    p.credit_as.clone()
                }
            })
            .collect()
    }

    /// Every string's people, each once, in order; those in `leave` left
    /// out (the makers, named under "Made by"; a collection).
    fn all<'s>(
        &self,
        strings: impl IntoIterator<Item = &'s String>,
        leave: &[String],
    ) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for s in strings {
            if leave.contains(s) {
                continue;
            }
            for n in self.of(s) {
                if !out.contains(&n) && !leave.contains(&n) {
                    out.push(n);
                }
            }
        }
        out
    }
}

/// A family's name without the weight or style a subset's name records
/// may carry in it ("Iosevka Term Semibold": "Iosevka Term").
pub(super) fn family_alone(family: &str) -> String {
    const STYLES: [&str; 13] = [
        "thin",
        "extralight",
        "light",
        "regular",
        "medium",
        "semibold",
        "bold",
        "extrabold",
        "heavy",
        "black",
        "italic",
        "oblique",
        "book",
    ];
    let mut words: Vec<&str> = family.split_whitespace().collect();
    while words.len() > 1
        && words
            .last()
            .is_some_and(|w| STYLES.contains(&w.to_lowercase().as_str()))
    {
        words.pop();
    }
    words.join(" ")
}

/// What the roll is made from: one build's credits.
pub(super) struct Sources<'a> {
    pub songs: &'a [SongCredit],
    pub noteskins: &'a [SkinCredit],
    /// Every bundled skin, ours too (their names and parts, for the
    /// makers' works).
    pub all_skins: &'a [SkinCredit],
    pub announcers: &'a [AnnouncerCredit],
    pub fonts: &'a [FontCredit],
    pub video: &'a VideoCredit,
    pub code: &'a [CodeCredit],
    /// Every entry of `THIRD_PARTY.toml`, each build's.
    pub all_code: &'a [CodeCredit],
    pub crates: usize,
    pub std: Option<&'a StdCredit>,
    pub platform: &'a str,
    /// `LICENSES/MIT.txt`, its copyright line to fill in.
    pub mit: &'a str,
}

/// The people a record's string names, as the roll shows them (a chart's
/// `#CREDIT`, its spellings joined).
pub(super) fn names_of(people: &People, s: &str) -> Vec<String> {
    Names {
        people: &people.person,
    }
    .of(s)
}

/// Every string the records write for a person or a group (holders,
/// authors, chart credits), for `also`'s check.
fn record_strings(s: &Sources) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for song in s.songs {
        out.insert(song.artist.clone());
        for p in &song.parts {
            out.extend(p.holders.iter().cloned());
        }
        for c in &song.charts {
            out.insert(c.author.clone());
        }
    }
    for k in s.all_skins {
        out.insert(k.author.clone());
        for p in &k.parts {
            out.extend(p.holders.iter().cloned());
        }
    }
    for a in s.announcers {
        out.insert(a.author.clone());
        for p in &a.parts {
            out.extend(p.holders.iter().cloned());
        }
        for t in &a.trained_on {
            out.extend(t.holders.iter().cloned());
        }
    }
    for c in s.all_code {
        out.extend(c.holders.iter().cloned());
    }
    out
}

fn push_unique(out: &mut Vec<String>, s: impl Into<String>) {
    let s = s.into();
    if !s.is_empty() && !out.contains(&s) {
        out.push(s);
    }
}

/// MIT's notice with `holders`' copyright lines.
fn mit_notice(mit: &str, holders: &[String]) -> String {
    super::fill_mit(mit, holders).trim_end().to_string()
}

/// One person's work `id` (`credits/people.toml`'s `works`), from its
/// record: refused where it names none, or one the person is not a holder
/// of.
fn work(person: &Person, id: &str, s: &Sources) -> Result<WorkCredit> {
    let mine = |holders: &[String]| {
        holders
            .iter()
            .any(|h| h == &person.name || person.also.contains(h))
    };
    let what = format!("credits/people.toml: {}: work {id:?}", person.id);
    let (kind, name) = id.split_once(':').unwrap_or((id, ""));
    let parts = |parts: &[PartCredit]| -> Vec<PartCredit> {
        parts.iter().filter(|p| mine(&p.holders)).cloned().collect()
    };
    let notice = |parts: &[PartCredit]| {
        let mit: Vec<&PartCredit> = parts.iter().filter(|p| p.spdx == "MIT").collect();
        let mut holders: Vec<String> = Vec::new();
        for p in mit {
            for h in &p.holders {
                push_unique(&mut holders, h.clone());
            }
        }
        if holders.is_empty() {
            String::new()
        } else {
            mit_notice(s.mit, &holders)
        }
    };
    let w = match kind {
        "game" => WorkCredit {
            kind: "game".into(),
            name: "Dito Dito Infinito".into(),
            parts: vec![PartCredit {
                part: String::new(),
                spdx: "MIT".into(),
                holders: vec![person.name.clone()],
                url: super::license_url("MIT"),
                declared: String::new(),
            }],
            notice: mit_notice(s.mit, std::slice::from_ref(&person.name)),
        },
        "noteskin" => {
            let Some(k) = s.all_skins.iter().find(|k| k.name == name) else {
                bail!("{what}: no bundled noteskin is named so");
            };
            let p = parts(&k.parts);
            WorkCredit {
                kind: "noteskin".into(),
                name: k.name.clone(),
                notice: notice(&p),
                parts: p,
            }
        }
        "announcer" => {
            let Some(a) = s.announcers.iter().find(|a| a.name == name) else {
                bail!("{what}: no bundled announcer voice is named so");
            };
            let p = parts(&a.parts);
            WorkCredit {
                kind: "announcer".into(),
                name: a.name.clone(),
                notice: notice(&p),
                parts: p,
            }
        }
        "code" => {
            let Some(c) = s.all_code.iter().find(|c| c.name == name) else {
                bail!("{what}: no entry of THIRD_PARTY.toml is named so");
            };
            if !mine(&c.holders) {
                bail!("{what}: they are none of its holders");
            }
            WorkCredit {
                kind: "code".into(),
                name: c.name.clone(),
                parts: vec![PartCredit {
                    part: String::new(),
                    spdx: c.spdx.clone(),
                    holders: vec![person.name.clone()],
                    url: c.license_url.clone(),
                    declared: String::new(),
                }],
                notice: c.notice.clone(),
            }
        }
        _ => bail!("{what}: names no kind of record (game, noteskin, announcer, code)"),
    };
    if w.parts.is_empty() {
        bail!("{what}: they hold no part of it");
    }
    Ok(w)
}

/// The roll from one build's credits, checked against `people` and
/// `tools`.
pub(super) fn roll(s: &Sources, people: &People, tools: &Tools) -> Result<Roll> {
    let names = Names {
        people: &people.person,
    };
    // Every `also` is a string some record writes: the file cannot go
    // stale.
    let strings = record_strings(s);
    for p in &people.person {
        for a in &p.also {
            if !strings.contains(a) {
                bail!(
                    "credits/people.toml: {}: {a:?} is written by no record",
                    p.id
                );
            }
        }
    }
    let makers: Vec<String> = people
        .person
        .iter()
        .filter(|p| !p.works.is_empty())
        .flat_map(|p| std::iter::once(p.name.clone()).chain(p.also.clone()))
        .collect();
    let mut roll = Roll::default();
    for p in people
        .person
        .iter()
        .filter(|p| !p.works.is_empty() && !p.omit)
    {
        let works = p
            .works
            .iter()
            .map(|w| work(p, w, s))
            .collect::<Result<Vec<_>>>()?;
        if p.works.iter().any(|w| w == "game") {
            roll.game_holders.push(p.name.clone());
        }
        roll.people.push(PersonCredit {
            id: p.id.clone(),
            name: p.name.clone(),
            latin: p.latin.clone(),
            link: p.link.clone(),
            roles: p.roles.clone(),
            works,
        });
    }
    roll.game_notice = mit_notice(s.mit, &roll.game_holders);

    // The collections: a holder of every song's charts that is a
    // collection's contributors.
    let mut collection_holders: Vec<String> = Vec::new();
    if let Some(first) = s.songs.first() {
        for p in &first.parts {
            for h in &p.holders {
                if h.ends_with(" contributors")
                    && s.songs
                        .iter()
                        .all(|song| song.parts.iter().any(|q| q.holders.contains(h)))
                {
                    push_unique(&mut collection_holders, h.clone());
                }
            }
        }
    }
    roll.collections = collection_holders
        .iter()
        .map(|h| h.trim_end_matches(" contributors").to_string())
        .collect();
    let mut leave = makers.clone();
    leave.extend(collection_holders.iter().cloned());

    for (i, song) in s.songs.iter().enumerate() {
        let parts = song
            .parts
            .iter()
            .map(|p| {
                let mut strings: Vec<String> = p.holders.clone();
                if p.part == "charts" {
                    strings.extend(
                        song.charts
                            .iter()
                            .filter(|c| !c.author.is_empty())
                            .map(|c| c.author.clone()),
                    );
                }
                RollPart {
                    part: p.part.clone(),
                    people: names.all(&strings, &leave),
                }
            })
            .collect();
        roll.songs.push(ddi_library::credits::SongLine {
            song: i,
            title: song.title.clone(),
            parts,
        });
    }
    for (i, k) in s.noteskins.iter().enumerate() {
        let holders: Vec<String> = k.parts.iter().flat_map(|p| p.holders.clone()).collect();
        roll.noteskins.push(WorkLine {
            index: i,
            trained: 0,
            name: k.name.clone(),
            people: names.all(&holders, &leave),
        });
    }
    for (i, a) in s.announcers.iter().enumerate() {
        for (j, t) in a.trained_on.iter().enumerate() {
            roll.readings.push(WorkLine {
                index: i,
                trained: j,
                name: t.what.clone(),
                people: names.all(&t.holders, &leave),
            });
        }
    }

    // "Built with".
    let mut fonts = Vec::new();
    for f in s.fonts {
        push_unique(&mut fonts, family_alone(&f.family));
    }
    roll.groups.push(GroupLine {
        group: "fonts".into(),
        names: fonts,
        count: s.fonts.len(),
        items: Vec::new(),
    });
    let mut video = vec![s.video.name.clone()];
    for c in &s.video.components {
        push_unique(&mut video, c.short.clone());
    }
    roll.groups.push(GroupLine {
        group: "video".into(),
        count: video.len(),
        names: video,
        items: Vec::new(),
    });
    for group in ["code", "importer", "emoji", "hand"] {
        let items: Vec<usize> = s
            .code
            .iter()
            .enumerate()
            .filter(|(_, c)| c.group == group)
            .map(|(i, _)| i)
            .collect();
        if items.is_empty() {
            continue;
        }
        let mut shown = Vec::new();
        for &i in &items {
            let c = &s.code[i];
            if c.project.is_empty() {
                for n in names.all(&c.holders, &leave) {
                    push_unique(&mut shown, n);
                }
            } else {
                push_unique(&mut shown, c.project.clone());
            }
        }
        roll.groups.push(GroupLine {
            group: group.into(),
            names: shown,
            count: items.len(),
            items,
        });
    }
    roll.groups.push(GroupLine {
        group: "libraries".into(),
        names: s.std.iter().map(|_| "Rust".to_string()).collect(),
        // The crates: "Rust and its N libraries".
        count: s.crates,
        items: Vec::new(),
    });
    let in_build = |t: &&Tool| super::in_build(&t.platforms, s.platform);
    roll.tools = tools
        .tool
        .iter()
        .filter(in_build)
        .map(|t| ToolCredit {
            name: t.name.clone(),
            made: t.made.clone(),
            link: t.link.clone(),
            assistant: t.assistant,
        })
        .collect();
    let plain: Vec<String> = roll
        .tools
        .iter()
        .filter(|t| !t.assistant)
        .map(|t| t.name.clone())
        .collect();
    if !plain.is_empty() {
        roll.groups.push(GroupLine {
            group: "tools".into(),
            count: plain.len(),
            names: plain,
            items: Vec::new(),
        });
    }
    // The models whose output ships, from the announcers' records: the
    // line goes by itself when no voice is made with one.
    for a in s.announcers {
        let model = a
            .made_with
            .split(" (")
            .next()
            .unwrap_or_default()
            .trim()
            .to_string();
        if model.is_empty() {
            continue;
        }
        match roll.models.iter_mut().find(|m| m.name == model) {
            Some(m) => push_unique(&mut m.made, a.name.clone()),
            None => roll.models.push(ModelCredit {
                name: model,
                made: vec![a.name.clone()],
                link: a.model_url.clone(),
            }),
        }
    }
    if !roll.models.is_empty() {
        roll.groups.push(GroupLine {
            group: "speech".into(),
            names: roll.models.iter().map(|m| m.name.clone()).collect(),
            count: roll.models.len(),
            items: Vec::new(),
        });
    }
    let assistants: Vec<String> = roll
        .tools
        .iter()
        .filter(|t| t.assistant)
        .map(|t| t.name.clone())
        .collect();
    if !assistants.is_empty() {
        roll.groups.push(GroupLine {
            group: "assistants".into(),
            count: assistants.len(),
            names: assistants,
            items: Vec::new(),
        });
    }
    for (i, c) in s.code.iter().enumerate() {
        if !c.trademark.is_empty() {
            if !c.what.contains(&c.trademark) {
                bail!(
                    "THIRD_PARTY.toml: {}: its trademark line is not its `what`'s",
                    c.name
                );
            }
            roll.marks.push(MarkLine {
                line: c.trademark.clone(),
                code: i,
            });
        }
    }
    Ok(roll)
}

/// Rust's standard library as the installed toolchain ships its notices
/// (`<sysroot>/share/doc/rust/COPYRIGHT-library.html`'s short version and
/// in-tree files, and `licenses/`' texts of the licences they name). Its
/// out-of-tree dependencies are left to that file: it lists the
/// toolchain's build tools' crates with them, and which are compiled into
/// which target is not said there. A toolchain that cannot be asked, or
/// ships none of those files, is an error that says what is missing and
/// where it was looked for: the credits are never written without them.
pub(super) fn std_credit() -> Result<StdCredit> {
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".into());
    let run = |arg: &str| -> Result<String> {
        let out = std::process::Command::new(&rustc)
            .arg(arg)
            .output()
            .with_context(|| {
                format!("running `{rustc} {arg}` for the standard library's notices")
            })?;
        if !out.status.success() {
            bail!("`{rustc} {arg}` failed: the standard library's notices are the toolchain's");
        }
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    };
    let sysroot = run("--print=sysroot")?;
    let version = run("--version")?;
    std_credit_at(Path::new(&sysroot), version)
}

/// [`std_credit`] from the toolchain at `sysroot`, `version` its
/// `rustc --version`.
fn std_credit_at(sysroot: &Path, version: String) -> Result<StdCredit> {
    let doc = sysroot.join("share/doc/rust");
    let html_path = doc.join("COPYRIGHT-library.html");
    let html = fs::read_to_string(&html_path).with_context(|| {
        format!(
            "the toolchain ships no notices of Rust's standard library: {} is not there (looked for in {}); \
             the credits must carry them",
            "COPYRIGHT-library.html",
            doc.display()
        )
    })?;
    let (notice, licenses) = std_notice(&html).with_context(|| {
        format!(
            "{}: no short version and out-of-tree dependencies sections to take the standard library's notices from",
            html_path.display()
        )
    })?;
    let mut text = notice;
    for id in &licenses {
        let path = doc.join("licenses").join(format!("{id}.txt"));
        let t = fs::read_to_string(&path).with_context(|| {
            format!(
                "the toolchain ships no text of {id}, which the standard library's notices name: {}.txt is not there (looked for in {})",
                id,
                doc.join("licenses").display()
            )
        })?;
        text.push_str(&format!("\n\n--- {id} ---\n\n{}", t.trim_end()));
    }
    Ok(StdCredit {
        name: "The Rust Standard Library".into(),
        version,
        license: "Apache-2.0 OR MIT".into(),
        notice: text,
        source: "https://github.com/rust-lang/rust/tree/main/library".into(),
    })
}

/// The notices' text from the toolchain's HTML: its short and longer
/// versions and its in-tree files (their paths, licences and
/// copyrights), as plain lines; and the licences they name, each once.
pub(super) fn std_notice(html: &str) -> Option<(String, Vec<String>)> {
    let start = html.find("<h2 id=\"short-version\"")?;
    let end = html.find("<h2 id=\"out-of-tree-dependencies\"")?;
    let section = &html[start..end];
    let mut lines: Vec<String> = Vec::new();
    let mut licenses: Vec<String> = Vec::new();
    for raw in section.split('\n') {
        let text = strip_tags(raw);
        let text = text.trim();
        if text.is_empty() {
            continue;
        }
        if let Some(expr) = text.strip_prefix("License:") {
            for id in expr
                .replace(['(', ')'], " ")
                .split_whitespace()
                .filter(|w| !matches!(*w, "AND" | "OR" | "WITH"))
            {
                if !licenses.contains(&id.to_string()) {
                    licenses.push(id.to_string());
                }
            }
        }
        lines.push(text.to_string());
    }
    licenses.sort();
    Some((lines.join("\n"), licenses))
}

/// `s` without its HTML tags, its few entities read.
fn strip_tags(s: &str) -> String {
    let mut out = String::new();
    let mut tag = false;
    for c in s.chars() {
        match c {
            '<' => tag = true,
            '>' => tag = false,
            c if !tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A toolchain that ships none of the standard library's notices, or
    /// not every licence text they name, is refused with what is missing
    /// and where it was looked for (the credits were written without
    /// them, saying nothing); one that ships them gives them.
    #[test]
    fn a_toolchain_without_the_standard_librarys_notices_is_refused() {
        let root = crate::repo_root()
            .join("target/scratch")
            .join(format!("xtask-std-notices-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let doc = root.join("share/doc/rust");
        fs::create_dir_all(doc.join("licenses")).unwrap();
        let said = |r: &dyn std::fmt::Debug| format!("{r:?}");
        let got = said(&std_credit_at(&root, "rustc 1.0.0".into()));
        assert!(
            got.contains("COPYRIGHT-library.html") && got.contains(&doc.display().to_string()),
            "{got}"
        );
        let html = "<h2 id=\"short-version\">Short version</h2>\n<p>License: Apache-2.0 OR MIT</p>\n<h2 id=\"out-of-tree-dependencies\">Out</h2>\n";
        fs::write(doc.join("COPYRIGHT-library.html"), html).unwrap();
        fs::write(doc.join("licenses/MIT.txt"), "MIT text\n").unwrap();
        let got = said(&std_credit_at(&root, "rustc 1.0.0".into()));
        assert!(got.contains("Apache-2.0.txt"), "{got}");
        fs::write(doc.join("licenses/Apache-2.0.txt"), "Apache text\n").unwrap();
        let credit = std_credit_at(&root, "rustc 1.0.0".into());
        let notice = format!("{:?}", credit.as_ref().map(|c| &c.notice));
        assert!(
            notice.contains("--- Apache-2.0 ---") && notice.contains("--- MIT ---"),
            "{notice}"
        );
        let _ = fs::remove_dir_all(&root);
    }

    /// Every check of 4.4 refuses what it is there to refuse.
    #[test]
    fn the_records_are_checked() {
        // An entry with no tier, a group that is none, a trademark on
        // what is not a mark.
        assert!(check_entry("t", "code", "code", "").is_ok());
        assert!(check_entry("t", "sound", "code", "").is_err());
        assert!(check_entry("t", "code", "elsewhere", "").is_err());
        assert!(check_entry("t", "code", "code", "TM").is_err());
        assert!(check_entry("t", "mark", "mark", "").is_err());
        // An unknown key, a role outside the list.
        assert!(parse_people("[[person]]\nid = \"a\"\nname = \"A\"\nnick = \"x\"\n").is_err());
        assert!(
            parse_people("[[person]]\nid = \"a\"\nname = \"A\"\nroles = [\"boss\"]\n").is_err()
        );
        assert!(
            parse_people("[[person]]\nid = \"a\"\nname = \"A\"\nroles = [\"music\"]\n").is_ok()
        );
        // A courtesy entry with a licence text, or not a courtesy one.
        let tool = "[[tool]]\nname = \"T\"\nmade = \"m\"\ncourtesy = true\n";
        assert!(parse_tools(tool).is_ok());
        assert!(parse_tools(&format!("{tool}notice = \"LICENSES/MIT.txt\"\n")).is_err());
        assert!(parse_tools("[[tool]]\nname = \"T\"\nmade = \"m\"\ncourtesy = false\n").is_err());
        assert!(parse_tools(&format!("{tool}platforms = [\"phone\"]\n")).is_err());
        // Special thanks: an unknown key, a reason it does not know, a
        // group of nobody, a link that is no https address.
        let thanks = "[[group]]\nreason = \"livestreams\"\n[[group.name]]\nname = \"A\"\n";
        assert_eq!(parse_thanks(thanks).unwrap()[0].names[0].name, "A");
        assert!(parse_thanks(&format!("{thanks}nick = \"x\"\n")).is_err());
        assert!(parse_thanks(&thanks.replace("livestreams", "cooking")).is_err());
        assert!(parse_thanks("[[group]]\nreason = \"livestreams\"\n").is_err());
        assert!(parse_thanks(&format!("{thanks}link = \"http://example.org\"\n")).is_err());
        assert!(parse_thanks("[[thanks]]\nname = \"A\"\n").is_err());
        // An obliged entry without its notice.
        let mut c = CodeCredit {
            name: "c".into(),
            what: String::new(),
            files: Vec::new(),
            spdx: "MIT".into(),
            license: "MIT".into(),
            holders: Vec::new(),
            source: String::new(),
            commit: String::new(),
            license_url: "https://opensource.org/license/mit".into(),
            notice: String::new(),
            version: String::new(),
            licenses: Vec::new(),
            kind: "code".into(),
            group: "code".into(),
            project: String::new(),
            trademark: String::new(),
            obliged: true,
        };
        assert!(check_obliged(&c).is_err());
        c.notice = "Copyright".into();
        assert!(check_obliged(&c).is_ok());
    }

    /// The repository's own records: an `also` that names nothing, or a
    /// work that is no record, is refused; the roll names its people and
    /// licences.
    #[test]
    fn the_roll_is_made_from_the_records() {
        let root = crate::repo_root();
        let mut credits = super::super::collect(&root).unwrap();
        credits.for_platform("web").unwrap();
        let roll = &credits.roll;
        assert_eq!(roll.people.len(), 1);
        let me = &roll.people[0];
        assert_eq!(
            (me.name.as_str(), me.latin.as_str(), me.link.as_str()),
            ("すごいジャン", "sugoijan", "https://sugoijan.dev/")
        );
        assert!(me.roles.is_empty());
        assert!(me.works.iter().any(|w| w.kind == "game"));
        assert!(roll.game_notice.contains("\nCopyright (c) すごいジャン\n"));
        assert_eq!(roll.collections, ["OutFox Serenity"]);
        let beatucada = &roll.songs[0];
        let charts = beatucada.parts.iter().find(|p| p.part == "charts").unwrap();
        assert!(charts.people.contains(&"DJGRS".to_string()));
        assert!(!charts.people.iter().any(|p| p.contains("contributors")));
        let dream = &roll.songs[1];
        let dream_charts = dream.parts.iter().find(|p| p.part == "charts").unwrap();
        assert!(dream_charts.people.contains(&"-YOSEFU-".to_string()));
        assert!(!dream_charts.people.iter().any(|p| p.contains("in a Dream")));
        // Nobody of "Made by" among the others.
        for line in roll.noteskins.iter().chain(&roll.readings) {
            assert!(
                !line.people.iter().any(|p| p == "すごいジャン"),
                "{}",
                line.name
            );
        }
        let groups: Vec<&str> = roll.groups.iter().map(|g| g.group.as_str()).collect();
        assert_eq!(
            groups,
            [
                "fonts",
                "video",
                "code",
                "emoji",
                "hand",
                "libraries",
                "tools",
                "speech",
                "assistants"
            ]
        );
        // Special thanks as credits/thanks.toml writes it.
        assert_eq!(roll.thanks.len(), 1);
        let zoe = &roll.thanks[0];
        assert_eq!(zoe.reason, "livestreams");
        assert_eq!(
            zoe.names
                .iter()
                .map(|n| (n.name.as_str(), n.link.as_str(), n.chat, n.key.as_str()))
                .collect::<Vec<_>>(),
            [("Zoe", "https://www.twitch.tv/zoe_apple", true, "zoe")]
        );
        let speech = roll.groups.iter().find(|g| g.group == "speech").unwrap();
        assert_eq!(speech.names, ["Kokoro-82M"]);
        assert_eq!(roll.marks.len(), 1);

        let people = read_people(&root).unwrap();
        let tools = read_tools(&root).unwrap();
        let sources = credits.sources("web");
        let mut stale = People {
            person: people.person.clone(),
        };
        stale.person[1].also.push("Nobody at all".into());
        assert!(roll_of(&sources, &stale, &tools).is_err());
        let mut wrong = People {
            person: people.person.clone(),
        };
        wrong.person[0].works.push("noteskin:CF_ALLOY".into());
        assert!(roll_of(&sources, &wrong, &tools).is_err());
        wrong.person[0].works.pop();
        wrong.person[0].works.push("song:beatucada".into());
        assert!(roll_of(&sources, &wrong, &tools).is_err());
    }

    fn roll_of(s: &Sources, p: &People, t: &Tools) -> Result<Roll> {
        roll(s, p, t)
    }

    #[test]
    fn a_family_is_named_without_its_weight() {
        assert_eq!(family_alone("Iosevka Term Semibold"), "Iosevka Term");
        assert_eq!(family_alone("Iosevka Custom Extrabold"), "Iosevka Custom");
        assert_eq!(family_alone("Noto Sans CJK JP"), "Noto Sans CJK JP");
        assert_eq!(family_alone("Bold"), "Bold");
    }

    /// The toolchain's notices read as lines, with the licences they name.
    #[test]
    fn the_standard_library_notice_is_read() {
        let html = "<h2 id=\"short-version\">Short version</h2>\n\nThe Rust Standard Library is dual-licensed.\n\
            <p><b>License:</b> Apache-2.0 OR MIT</p>\n<p><b>Copyright:</b> The Rust Project Developers</p>\n\
            <p><b>License:</b> Unicode-3.0</p>\n<h2 id=\"out-of-tree-dependencies\">x</h2>";
        let (text, licenses) = std_notice(html).unwrap();
        assert!(text.starts_with("Short version\nThe Rust Standard Library is dual-licensed."));
        assert!(text.contains("License: Apache-2.0 OR MIT"));
        assert_eq!(licenses, ["Apache-2.0", "MIT", "Unicode-3.0"]);
        assert!(std_notice("<p>nothing</p>").is_none());
    }
}
