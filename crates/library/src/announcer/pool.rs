//! An announcer as a pool of takes (plan `announcers`, "Pools of
//! takes"): a take is one sound file with the events (the lines) it may
//! be said for, its language and its tags. A pack's folders build the
//! pool ([`Pool::plain`]: a line folder is an event, a language folder
//! above it a language); the player's choices filter it
//! ([`Pool::resolve`]: a language, or several mixed; tags switched off),
//! and what is left is the same shape as before, each line's sounds
//! ([`Kept::lines`]), which the session speaks as it always did (its
//! fallbacks, shuffles, precedence and timing).
//!
//! A pack says what it offers in `announcer.ini`, in the format skins'
//! `metrics.ini` uses (plan `skin-parameters`), with a type of
//! its own, `Type=Language`, and its names in each language:
//!
//! ```ini
//! [Announcer]
//! Name=Mr. Clank
//! Name.ja=ガキンさん
//!
//! [Parameters]
//! List=Language
//!
//! [Parameter Language]
//! Type=Language
//! Languages=en,ja
//! Mixed=1
//! ```
//!
//! A pack without it reads as before: every sound of its line folders.

use std::collections::{BTreeMap, BTreeSet};

use ddi_noteskin::ini::Ini;
use ddi_noteskin::params::{Declared, Parameter, Value, Values};
use ddi_voice_director::{Class, Sense, When};
use serde::{Deserialize, Serialize};

use super::script::{Hold, Stop};
use super::{Kept, Line};
use crate::path::RelPathBuf;

/// The file a pack declares itself in.
pub const DECLARATION: &str = "announcer.ini";
/// Characters of `announcer.ini` read, at most (the rest is left out).
pub const MAX_DECLARATION: usize = 64 << 10;
/// The name the Language parameter's value is kept under, whatever the
/// pack calls it.
pub const LANGUAGE: &str = "Language";
/// The Language parameter's value for every language the pack mixes.
pub const MIXED: &str = "mixed";
/// The languages a pack may offer, at most.
pub const MAX_LANGUAGES: usize = 16;
/// The language a game language no voice speaks falls back to first.
pub const FALLBACK_LANGUAGE: &str = "en";

/// One sound and what it may be said for.
#[derive(Clone, Debug, PartialEq)]
pub struct Take {
    /// Relative to the announcer's folder.
    pub file: RelPathBuf,
    /// The lines it may be said for (one or several), in order.
    pub events: Vec<Line>,
    /// Its language's tag (lower case), if it has one: a take without
    /// one is said in every language.
    pub lang: Option<String>,
    /// The pack's own words for it (a switchable tag leaves it out when
    /// switched off).
    pub tags: Vec<String>,
    /// Its share against the line's other takes when languages are
    /// mixed (1: as any other; 0: never).
    pub weight: f64,
    /// A sense of the pack's for it, whatever its line's (`sense`, round
    /// S7a; plan `announcer-revamp`, O3).
    pub sense: Option<Sense>,
    /// Said only for a moment that meets these (`when`, round S7a).
    pub when: Option<When>,
}

/// What a pack's script says of one of its lines (`pack:line`, round
/// S7a; plan `announcer-revamp`, section 2.10): a class (O16: lower or
/// raise, never the opening class) and a sense (O3) of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineMark {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<Class>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sense: Option<Sense>,
}

/// What a take carries besides its sound (round S7a).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TakeMark {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sense: Option<Sense>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<When>,
}

impl TakeMark {
    fn of(take: &Take) -> TakeMark {
        TakeMark {
            sense: take.sense,
            when: take.when.clone(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.sense.is_none() && self.when.is_none()
    }
}

/// What a scripted pack's resolved lines carry besides their sounds
/// (round S7a): its lines' classes and senses and its takes' senses and
/// conditions, which the session hands the director. A pack that says
/// none has none, and its resolved lines are as before.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Marks {
    /// By the line's folder.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub lines: BTreeMap<String, LineMark>,
    /// By the line's folder, then the take's path.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub takes: BTreeMap<String, BTreeMap<String, TakeMark>>,
    /// A file taken for one line by several takes with other marks
    /// (round FD, item 1): by the line's folder, then the file's path,
    /// each of its sounds' marks in the order the line lists them
    /// ([`Kept::lines`]: each take's, as many times as its weight); such
    /// a file is not in [`Marks::takes`] for that line. Its `k`th sound
    /// the voice holds says the `k`th, wrapping ([`Marks::take_at`]).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub each: BTreeMap<String, BTreeMap<String, Vec<TakeMark>>>,
    /// The files its script takes twice for one line with other marks
    /// or tags ([`Twice`]): what the log says as its voice is made.
    #[serde(skip)]
    pub twice: Vec<Twice>,
}

/// A file a pack's script takes twice for one line with another `when`,
/// sense or tags (round FD, item 1, the maintainer, 2026-12-19: allowed,
/// "maybe to have a placeholder while a final line isn't recorded yet",
/// and the author warned): two takes, each with its own marks; which
/// differ.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Twice {
    /// Its path in the pack.
    pub file: String,
    pub line: Line,
    pub tags: bool,
    pub when: bool,
    pub sense: bool,
}

impl Twice {
    /// How its takes differ, in the log's fixed words (`tags`, `when`,
    /// `sense`, apart by commas).
    pub fn differ(&self) -> String {
        [
            (self.tags, "tags"),
            (self.when, "when"),
            (self.sense, "sense"),
        ]
        .iter()
        .filter(|(d, _)| *d)
        .map(|(_, w)| *w)
        .collect::<Vec<_>>()
        .join(",")
    }
}

impl Marks {
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
            && self.takes.is_empty()
            && self.each.is_empty()
            && self.twice.is_empty()
    }

    /// The pack's mark for `line` (by folder), if it gave one.
    pub fn line(&self, folder: &str) -> Option<&LineMark> {
        self.lines.get(folder)
    }

    /// The pack's mark for take `file` of `line` (by folder): a file
    /// several takes of the line share with other marks has none here
    /// ([`Marks::take_at`]).
    pub fn take(&self, folder: &str, file: &str) -> Option<&TakeMark> {
        self.takes.get(folder).and_then(|t| t.get(file))
    }

    /// The pack's mark for the `k`th sound of file `file` of `line` (by
    /// folder) a voice holds, from 0: of a file several takes of the line
    /// share with other marks, the `k`th of theirs, wrapping
    /// ([`Marks::each`]); else [`Marks::take`]'s.
    pub fn take_at(&self, folder: &str, file: &str, k: usize) -> Option<&TakeMark> {
        match self.each.get(folder).and_then(|e| e.get(file)) {
            Some(marks) if !marks.is_empty() => Marks::kth(marks, k),
            _ => self.take(folder, file),
        }
    }

    /// The mark of the `k`th sound of a file whose takes are `marks`, in
    /// order, from 0: the `k`th, wrapping; none where there are none (a
    /// voice's, `ddi_session`'s, too).
    pub fn kth(marks: &[TakeMark], k: usize) -> Option<&TakeMark> {
        (!marks.is_empty()).then(|| &marks[k % marks.len()])
    }

    /// Whether any take of `line` (by folder) is said only under
    /// conditions.
    pub fn has_conditions(&self, folder: &str) -> bool {
        self.takes
            .get(folder)
            .is_some_and(|t| t.values().any(|m| m.when.is_some()))
            || self
                .each
                .get(folder)
                .is_some_and(|e| e.values().flatten().any(|m| m.when.is_some()))
    }
}

/// A tag a pack lets the player switch off (`Profanity: On / Off`).
#[derive(Clone, Debug, PartialEq)]
pub struct Tag {
    pub name: String,
    /// What Options calls it (the pack's words: data).
    pub label: String,
    /// On (its takes said) unless the player switched it off.
    pub default: bool,
}

/// An announcer's takes and what it offers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pool {
    pub takes: Vec<Take>,
    /// The languages it offers, in the order offered.
    pub languages: Vec<String>,
    /// It offers its languages mixed.
    pub mixed: bool,
    /// The tags it lets the player switch off.
    pub tags: Vec<Tag>,
    /// Its script's classes and senses for its lines (`pack:line`), by
    /// line, in the order given.
    pub lines: Vec<(Line, LineMark)>,
    /// The files its script takes twice for one line with other marks or
    /// tags (round FD, item 1).
    pub twice: Vec<Twice>,
}

/// What `announcer.ini` declares: the pack's names, its Language
/// parameter and the rest.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Declaration {
    /// Its name by language tag (`""`: in any other).
    pub names: BTreeMap<String, String>,
    /// The languages its Language parameter offers, in order (none: the
    /// voices' folders, sorted).
    pub languages: Vec<String>,
    /// Each language's name where the pack gives one (`Labels=`).
    pub language_labels: BTreeMap<String, String>,
    /// Its Language parameter offers Mixed.
    pub mixed: bool,
    /// Its other parameters, as a skin's are declared.
    pub parameters: Vec<Parameter>,
    pub warnings: Vec<String>,
}

/// A language tag's primary subtag, in lower case (`ja-JP` → `ja`).
fn primary(tag: &str) -> String {
    tag.split(['-', '_'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}

/// Whether a folder's name reads as a language's tag (`en`, `ja`,
/// `pt-BR`, `zh-Hant`): a language folder of a declared pack.
pub fn is_language(name: &str) -> bool {
    let mut parts = name.split('-');
    let first = parts.next().unwrap_or_default();
    (2..=3).contains(&first.len())
        && first.bytes().all(|b| b.is_ascii_alphabetic())
        && parts.all(|p| (2..=8).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_alphanumeric()))
}

/// A language's tag as kept: as written, the primary subtag in lower case.
pub fn language_tag(name: &str) -> String {
    match name.split_once('-') {
        Some((p, rest)) => format!("{}-{rest}", p.to_ascii_lowercase()),
        None => name.to_ascii_lowercase(),
    }
}

/// Of `offered` (tags), the one that speaks for the game's language
/// `game`: the same tag, else the same primary subtag (`ja-JP` → `ja`),
/// else English ([`FALLBACK_LANGUAGE`]), else the first.
pub fn pick_language<'a>(offered: &'a [String], game: &str) -> Option<&'a String> {
    offered
        .iter()
        .find(|t| t.eq_ignore_ascii_case(game))
        .or_else(|| offered.iter().find(|t| primary(t) == primary(game)))
        .or_else(|| offered.iter().find(|t| primary(t) == FALLBACK_LANGUAGE))
        .or_else(|| offered.first())
}

impl Declaration {
    /// `announcer.ini`'s text, read as skins' metrics are.
    pub fn parse(text: &str) -> Declaration {
        let text: String = text.chars().take(MAX_DECLARATION).collect();
        let ini = Ini::parse(&text);
        let mut d = Declaration::default();
        // The names: `Name`, then `Name.<tag>` for each language.
        for (key, value) in ini.section("Announcer") {
            let value = value.trim();
            if value.is_empty() {
                continue;
            }
            let name: String = value.chars().take(ddi_noteskin::params::MAX_LABEL).collect();
            if key.eq_ignore_ascii_case("Name") {
                d.names.insert(String::new(), name);
            } else if let Some(tag) = key
                .split_once('.')
                .filter(|(k, _)| k.eq_ignore_ascii_case("Name"))
                .map(|(_, t)| t.trim())
                .filter(|t| is_language(t))
            {
                d.names.insert(language_tag(tag), name);
            }
        }
        // The Language parameter, ours; the rest as a skin declares them.
        let listed: Vec<String> = ini
            .get("Parameters", "List")
            .map(|l| l.split(',').map(|n| n.trim().to_string()).collect())
            .unwrap_or_default();
        let mut language = None;
        for name in &listed {
            let section = format!("Parameter {name}");
            let ty = ini.get(&section, "Type").map(str::trim);
            if ty.is_some_and(|t| t.eq_ignore_ascii_case("Language")) {
                if language.is_some() {
                    d.warnings
                        .push(format!("parameter {name}: a second Language, left out"));
                    continue;
                }
                language = Some(section);
            }
        }
        if let Some(section) = &language {
            let list = |key: &str| -> Vec<String> {
                ini.get(section, key)
                    .map(|l| l.split(',').map(|p| p.trim().to_string()).collect())
                    .unwrap_or_default()
            };
            let labels = list("Labels");
            for (i, tag) in list("Languages").into_iter().enumerate() {
                if !is_language(&tag) {
                    d.warnings.push(format!("\"{tag}\" is not a language's tag"));
                    continue;
                }
                let tag = language_tag(&tag);
                if d.languages.contains(&tag) || d.languages.len() == MAX_LANGUAGES {
                    continue;
                }
                if let Some(l) = labels.get(i).filter(|l| !l.is_empty()) {
                    d.language_labels.insert(
                        tag.clone(),
                        l.chars().take(ddi_noteskin::params::MAX_LABEL).collect(),
                    );
                }
                d.languages.push(tag);
            }
            d.mixed = ini.get(section, "Mixed").is_some_and(|m| {
                let m = m.trim();
                m == "1" || m.eq_ignore_ascii_case("true")
            });
        }
        let declared = Declared::from_ini(&ini);
        d.parameters = declared.parameters;
        d.warnings.extend(
            declared
                .warnings
                .into_iter()
                // Ours, which a skin's parser does not know.
                .filter(|w| !w.contains("not \"Language\"") && !w.contains("not \"language\"")),
        );
        d
    }

    /// Its name in UI language `ui`: that language's, else its primary
    /// subtag's, else its plain name.
    pub fn name(&self, ui: &str) -> Option<&str> {
        name_in(&self.names, ui)
    }
}

/// Of `names` (by language tag, `""` for any other), the one for UI
/// language `ui`: its own, else its primary subtag's, else the plain one.
fn name_in<'a>(names: &'a BTreeMap<String, String>, ui: &str) -> Option<&'a str> {
    names
        .get(&language_tag(ui))
        .or_else(|| names.get(&primary(ui)))
        .or_else(|| names.get(""))
        .map(String::as_str)
}

/// The Language row's choice, as kept in the announcer's values.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LanguageChoice {
    /// Same as game language: the default, kept as nothing.
    Game,
    /// One language, by its tag.
    One(String),
    /// Every language the pack offers, mixed.
    Mixed,
}

impl LanguageChoice {
    /// What `values` keep.
    pub fn of(values: &Values) -> LanguageChoice {
        match values.get(LANGUAGE) {
            Some(Value::Text(t)) if t.eq_ignore_ascii_case(MIXED) => LanguageChoice::Mixed,
            Some(Value::Text(t)) if is_language(t) => LanguageChoice::One(language_tag(t)),
            _ => LanguageChoice::Game,
        }
    }

    /// Its value to keep (`None`: the default, kept as nothing).
    pub fn value(&self) -> Option<Value> {
        match self {
            LanguageChoice::Game => None,
            LanguageChoice::One(t) => Some(Value::Text(t.clone())),
            LanguageChoice::Mixed => Some(Value::Text(MIXED.into())),
        }
    }
}

/// The name a switchable tag's value is kept under among the
/// announcer's values (apart from its parameters').
pub fn tag_value_name(tag: &str) -> String {
    format!("tag.{tag}")
}

/// What a pool comes to with the player's choices: each line's sounds,
/// and the languages spoken.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chosen {
    pub lines: BTreeMap<String, Vec<RelPathBuf>>,
    /// What its script says of the lines and the takes kept (round S7a).
    pub marks: Marks,
    /// The languages its takes were taken from (none: a pack without
    /// languages).
    pub languages: Vec<String>,
    /// What the choice is called among an announcer's shuffles: the
    /// languages and the tags left out (`""`: all of it, a pack without
    /// choices).
    pub key: String,
}

impl Pool {
    /// The pool a pack's folders make ([`Kept::lines`] and
    /// [`Kept::voices`]): each sound a take of its folder's line, in its
    /// language folder's language; the languages offered those `declared`
    /// lists that have a folder, then the other folders', sorted.
    pub fn plain(kept: &Kept, declared: &Declaration) -> Pool {
        let mut takes = Vec::new();
        let mut add = |lines: &BTreeMap<String, Vec<RelPathBuf>>, lang: Option<&String>| {
            for (folder, files) in lines {
                let Some(line) = Line::parse(folder) else {
                    continue;
                };
                for f in files {
                    takes.push(Take {
                        file: f.clone(),
                        events: vec![line],
                        lang: lang.cloned(),
                        tags: Vec::new(),
                        weight: 1.0,
                        sense: None,
                        when: None,
                    });
                }
            }
        };
        add(&kept.lines, None);
        for (lang, lines) in &kept.voices {
            add(lines, Some(lang));
        }
        let mut languages: Vec<String> = declared
            .languages
            .iter()
            .filter(|l| kept.voices.contains_key(*l))
            .cloned()
            .collect();
        for lang in kept.voices.keys() {
            if !languages.contains(lang) && languages.len() < MAX_LANGUAGES {
                languages.push(lang.clone());
            }
        }
        Pool {
            takes,
            mixed: declared.mixed && languages.len() > 1,
            languages,
            tags: Vec::new(),
            lines: Vec::new(),
            twice: Vec::new(),
        }
    }

    /// The pool a script built: its takes and tags; the languages it
    /// offers those it said, else those `declared` lists that its takes
    /// speak, then the others its takes speak; mixed as it said, else as
    /// declared.
    pub fn scripted(scripted: super::script::Scripted, declared: &Declaration) -> Pool {
        let spoken: Vec<&String> = scripted
            .takes
            .iter()
            .filter_map(|t| t.lang.as_ref())
            .collect();
        let (languages, mixed) = match scripted.languages {
            Some(said) => said,
            None => {
                let mut langs: Vec<String> = declared
                    .languages
                    .iter()
                    .filter(|l| spoken.contains(l))
                    .cloned()
                    .collect();
                for l in spoken {
                    if !langs.contains(l) && langs.len() < MAX_LANGUAGES {
                        langs.push(l.clone());
                    }
                }
                (langs, declared.mixed)
            }
        };
        Pool {
            takes: scripted.takes,
            mixed: mixed && languages.len() > 1,
            languages,
            tags: scripted.tags,
            lines: scripted.lines,
            twice: scripted.twice,
        }
    }

    /// The languages `choice` speaks for the game's language `game`.
    pub fn languages_for(&self, choice: &LanguageChoice, game: &str) -> Vec<String> {
        match choice {
            LanguageChoice::Mixed if self.mixed => self.languages.clone(),
            LanguageChoice::One(t) if self.languages.contains(t) => vec![t.clone()],
            _ => pick_language(&self.languages, game)
                .cloned()
                .into_iter()
                .collect(),
        }
    }

    /// The tags switched off by `values` (or off by default).
    pub fn tags_off(&self, values: &Values) -> BTreeSet<String> {
        self.tags
            .iter()
            .filter(|t| match values.get(&tag_value_name(&t.name)) {
                Some(Value::Bool(on)) => !on,
                _ => !t.default,
            })
            .map(|t| t.name.clone())
            .collect()
    }

    /// The takes `values` keep for the game's language `game`, as each
    /// line's sounds: those of the languages chosen (and those of no
    /// language), none tagged with a tag switched off. A take of several
    /// lines is a sound of each; a weight above 1 when languages are
    /// mixed makes a take that many sounds of its line (at most four),
    /// one of 0 none.
    pub fn resolve(&self, values: &Values, game: &str) -> Chosen {
        let choice = LanguageChoice::of(values);
        let languages = self.languages_for(&choice, game);
        let off = self.tags_off(values);
        let mixed = languages.len() > 1;
        let mut lines: BTreeMap<String, Vec<RelPathBuf>> = BTreeMap::new();
        let mut marks = Marks::default();
        // Each line's files' sounds' marks, in the order listed (round FD:
        // a file several takes share keeps each take's own).
        let mut sounds: BTreeMap<(String, String), Vec<TakeMark>> = BTreeMap::new();
        // How many of each line's file's takes give it sounds (review 6,
        // packs L1: a file is said to be taken twice only where two are).
        let mut kept: BTreeMap<(String, String), usize> = BTreeMap::new();
        for take in &self.takes {
            if take
                .lang
                .as_ref()
                .is_some_and(|l| !languages.contains(l))
            {
                continue;
            }
            if take.tags.iter().any(|t| off.contains(t)) {
                continue;
            }
            let copies = if mixed {
                take.weight.round().clamp(0.0, 4.0) as usize
            } else {
                usize::from(take.weight > 0.0)
            };
            let mark = TakeMark::of(take);
            for &event in &take.events {
                let folder = event.folder();
                let of = sounds
                    .entry((folder.clone(), take.file.to_string()))
                    .or_default();
                if copies > 0 {
                    *kept
                        .entry((folder.clone(), take.file.to_string()))
                        .or_default() += 1;
                }
                let files = lines.entry(folder).or_default();
                for _ in 0..copies {
                    files.push(take.file.clone());
                    of.push(mark.clone());
                }
            }
        }
        for ((folder, file), of) in sounds {
            match of.first() {
                Some(first) if of.iter().any(|m| m != first) => {
                    marks.each.entry(folder).or_default().insert(file, of);
                }
                Some(first) if !first.is_empty() => {
                    marks
                        .takes
                        .entry(folder)
                        .or_default()
                        .insert(file, first.clone());
                }
                _ => {}
            }
        }
        marks.twice = (self.twice.iter())
            .filter(|t| kept.get(&(t.line.folder(), t.file.clone())) >= Some(&2))
            .cloned()
            .collect();
        lines.retain(|_, f| !f.is_empty());
        for (line, mark) in &self.lines {
            if *mark != LineMark::default() {
                marks.lines.insert(line.folder(), *mark);
            }
        }
        let mut key = languages.join("+");
        for t in &off {
            key.push_str(&format!(" -{t}"));
        }
        Chosen {
            lines,
            marks,
            languages,
            key,
        }
    }
}

impl Kept {
    /// What its `announcer.ini` declares (nothing without one).
    pub fn declaration(&self) -> Declaration {
        self.ini.as_deref().map(Declaration::parse).unwrap_or_default()
    }

    /// Its name in UI language `ui`: its declaration's, else its own.
    pub fn display_name(&self, ui: &str) -> String {
        self.declaration()
            .name(ui)
            .map_or_else(|| self.name.clone(), str::to_string)
    }

    /// Its pool of takes with `values` chosen and the game's language
    /// `game`: its script's ([`super::script`]) where it has one that
    /// runs, else its folders' ([`Pool::plain`]); with why its script was
    /// refused, if it was.
    ///
    /// On a thread that must not be held (`script::Hold::Short`): Options,
    /// the announcer studio.
    pub fn pool_with(&self, values: &Values, game: &str) -> (Pool, Option<String>) {
        let (pool, stop) = self.pool_holding(values, game, Hold::Short);
        (pool, stop.map(|s| s.why))
    }

    /// [`Kept::pool_with`], its script run holding its thread as `hold`
    /// says, and why it stopped, by what (round SF: a stop of the clock
    /// alone does not stand).
    pub fn pool_holding(&self, values: &Values, game: &str, hold: Hold) -> (Pool, Option<Stop>) {
        let declared = self.declaration();
        let Some(source) = self.script.as_deref() else {
            return (Pool::plain(self, &declared), None);
        };
        let files: Vec<String> = self.sounds().into_iter().map(ToString::to_string).collect();
        let params = self.script_values(&declared, values);
        self.pool_of(super::script::run(source, &files, &params, game, hold), &declared)
    }

    /// [`Kept::pool_holding`] in turns (`script::run_in_turns`): the web's
    /// page given `pause` between slices.
    pub async fn pool_in_turns<F: std::future::Future<Output = ()>>(
        &self,
        values: &Values,
        game: &str,
        pause: impl FnMut() -> F,
    ) -> (Pool, Option<Stop>) {
        let declared = self.declaration();
        let Some(source) = self.script.as_deref() else {
            return (Pool::plain(self, &declared), None);
        };
        let files: Vec<String> = self.sounds().into_iter().map(ToString::to_string).collect();
        let params = self.script_values(&declared, values);
        let ran = super::script::run_in_turns(source, &files, &params, game, pause).await;
        self.pool_of(ran, &declared)
    }

    /// The pool a script's run came to: its own, or the folders'.
    fn pool_of(&self, ran: Result<super::script::Scripted, Stop>, declared: &Declaration) -> (Pool, Option<Stop>) {
        match ran {
            Ok(scripted) => (Pool::scripted(scripted, declared), None),
            Err(e) => (Pool::plain(self, declared), Some(e)),
        }
    }

    /// Its pool of takes with nothing chosen, in English
    /// ([`Kept::pool_with`]).
    pub fn pool(&self) -> Pool {
        self.pool_with(&Values::new(), FALLBACK_LANGUAGE).0
    }

    /// What its script reads of the player's `values`: each declared
    /// parameter's value (its default where none is kept), and the
    /// Language chosen (a tag or `mixed`; nothing for the game's).
    fn script_values(&self, declared: &Declaration, values: &Values) -> Values {
        let mut out: Values = declared
            .parameters
            .iter()
            .map(|p| {
                let v = values
                    .get(&p.name)
                    .and_then(|v| p.accept(v))
                    .unwrap_or_else(|| p.default.clone());
                (p.name.clone(), v)
            })
            .collect();
        if let Some(v) = LanguageChoice::of(values).value() {
            out.insert(LANGUAGE.into(), v);
        }
        out
    }

    /// What it offers the player ([`Offered`]), with `values` chosen, the
    /// game's language `game`.
    ///
    /// A stop of the clock alone is no refusal (round SF): its folders'
    /// offer for now, the script tried again at the next.
    pub fn offered(&self, values: &Values, game: &str) -> Offered {
        let declared = self.declaration();
        let (pool, stop) = self.pool_holding(values, game, Hold::Short);
        Offered {
            refused: stop.filter(Stop::stands).map(|s| s.why),
            ..Offered::of(&pool, &declared, values, game)
        }
    }

    /// Itself as `values` choose for the game's language `game`: its
    /// lines those the choices keep ([`Pool::resolve`]), its shuffles
    /// apart from another choice's ([`Kept::choice`]).
    pub fn resolve(&self, values: &Values, game: &str) -> Kept {
        self.resolve_said(values, game).0
    }

    /// [`Kept::resolve`], and why its script was refused, if it was (said
    /// in the log; its folders speak instead).
    pub fn resolve_said(&self, values: &Values, game: &str) -> (Kept, Option<String>) {
        let (kept, stop) = self.resolve_holding(values, game, Hold::Short);
        (kept, stop.map(|s| s.why))
    }

    /// Whether it is a pack of line folders alone (nothing to resolve).
    fn plain_folders(&self) -> bool {
        self.voices.is_empty() && self.ini.is_none() && self.script.is_none()
    }

    /// [`Kept::resolve_said`], its script run holding its thread as `hold`
    /// says (a thread of its own: `script::Hold::Own`), and why it
    /// stopped, by what: a stop of the clock alone does not stand
    /// (`script::Stop::stands`), so a resolution kept for later (song
    /// select's voice) is made again.
    pub fn resolve_holding(&self, values: &Values, game: &str, hold: Hold) -> (Kept, Option<Stop>) {
        if self.plain_folders() {
            // A pack of line folders alone: as it always was.
            return (self.clone(), None);
        }
        let (pool, stop) = self.pool_holding(values, game, hold);
        (self.resolved(&pool, values, game), stop)
    }

    /// [`Kept::resolve_holding`] in turns (`script::run_in_turns`).
    pub async fn resolve_in_turns<F: std::future::Future<Output = ()>>(
        &self,
        values: &Values,
        game: &str,
        pause: impl FnMut() -> F,
    ) -> (Kept, Option<Stop>) {
        if self.plain_folders() {
            return (self.clone(), None);
        }
        let (pool, stop) = self.pool_in_turns(values, game, pause).await;
        (self.resolved(&pool, values, game), stop)
    }

    /// Itself as `pool` resolves for `values` and `game`.
    fn resolved(&self, pool: &Pool, values: &Values, game: &str) -> Kept {
        let chosen = pool.resolve(values, game);
        Kept {
            name: self.name.clone(),
            files: chosen.lines.values().map(Vec::len).sum(),
            lines: chosen.lines,
            bytes: self.bytes,
            bundled: self.bundled,
            voices: BTreeMap::new(),
            ini: None,
            choice: chosen.key,
            script: None,
            others: Vec::new(),
            marks: chosen.marks,
        }
    }
}

/// What an announcer lets the player choose, and what the choices come
/// to, for Options' rows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Offered {
    /// Its names by language tag (`""`: in any other; its declaration's).
    pub names: BTreeMap<String, String>,
    /// The languages it offers (tags), in order, each with the pack's own
    /// name for it where it gives one.
    pub languages: Vec<(String, Option<String>)>,
    /// It offers them mixed.
    pub mixed: bool,
    /// What Same as game language speaks for the game's language now.
    pub game: Option<String>,
    /// The tags it lets the player switch off.
    pub tags: Vec<Tag>,
    /// Its other parameters.
    pub parameters: Vec<Parameter>,
    /// Why its script was refused (its folders speaking instead), if it
    /// was.
    pub refused: Option<String>,
    /// For each tag it lets the player switch off, the line it shows
    /// what the tag leaves out on ([`TagLine`]; Settings' tag rows'
    /// pictures, round PN). A tag no take of the language spoken carries
    /// has none.
    pub tagged: Vec<TagLine>,
    /// Song select's intro, the line Settings says a pack's choices with
    /// ([`Kept::sample`]), is said in each language it offers, each alone
    /// (round BP: its Language row's tiles then say it, each in its own
    /// language; [`sample_in_each_language`]).
    pub said_in_each: bool,
}

/// A tag's line, as Settings shows it (round PN): of the lines that have
/// a take carrying the tag in the language spoken, the one with the most
/// takes (the first met of those with as many), and its takes there.
#[derive(Clone, Debug, PartialEq)]
pub struct TagLine {
    pub tag: String,
    pub line: Line,
    pub takes: Vec<TagTake>,
}

/// A take of a [`TagLine`]: its file, its words (its file's name read as
/// words, [`take_words`]) and whether it carries the tag.
#[derive(Clone, Debug, PartialEq)]
pub struct TagTake {
    pub file: RelPathBuf,
    pub words: String,
    pub tagged: bool,
}

/// What a take says, as its file's name reads (round PN: the pack keeps
/// no text of its takes): the name without its extension, underscores
/// read as spaces.
pub fn take_words(file: &RelPathBuf) -> String {
    let name = file.file_name();
    let stem = match name.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() => stem,
        _ => name,
    };
    stem.replace('_', " ").trim().to_string()
}

/// [`Offered::tagged`] of `pool`, its takes those spoken with `values`
/// for the game's language `game`: the languages [`Pool::resolve`]
/// speaks ([`Pool::languages_for`]), a take without a language always.
fn tag_lines(pool: &Pool, values: &Values, game: &str) -> Vec<TagLine> {
    let spoken = pool.languages_for(&LanguageChoice::of(values), game);
    let heard = |t: &&Take| t.lang.as_ref().is_none_or(|l| spoken.contains(l));
    let takes: Vec<&Take> = pool.takes.iter().filter(heard).collect();
    let mut lines: Vec<Line> = Vec::new();
    for t in &takes {
        for &line in &t.events {
            if !lines.contains(&line) {
                lines.push(line);
            }
        }
    }
    pool.tags
        .iter()
        .filter_map(|tag| {
            let of = |line: Line| takes.iter().filter(move |t| t.events.contains(&line));
            let mut best: Option<(Line, usize)> = None;
            for &line in &lines {
                if !of(line).any(|t| t.tags.contains(&tag.name)) {
                    continue;
                }
                let n = of(line).count();
                if best.is_none_or(|(_, m)| n > m) {
                    best = Some((line, n));
                }
            }
            let (line, _) = best?;
            Some(TagLine {
                tag: tag.name.clone(),
                line,
                takes: of(line)
                    .map(|t| TagTake {
                        file: t.file.clone(),
                        words: take_words(&t.file),
                        tagged: t.tags.contains(&tag.name),
                    })
                    .collect(),
            })
        })
        .collect()
}

impl Offered {
    fn of(pool: &Pool, declared: &Declaration, values: &Values, game: &str) -> Offered {
        Offered {
            refused: None,
            tagged: tag_lines(pool, values, game),
            said_in_each: sample_in_each_language(pool, values, game),
            names: declared.names.clone(),
            languages: pool
                .languages
                .iter()
                .map(|t| (t.clone(), declared.language_labels.get(t).cloned()))
                .collect(),
            mixed: pool.mixed,
            game: pick_language(&pool.languages, game).cloned(),
            tags: pool.tags.clone(),
            parameters: declared.parameters.clone(),
        }
    }

    /// Its name in UI language `ui`, where it declares one
    /// ([`Declaration::name`]).
    pub fn name(&self, ui: &str) -> Option<&str> {
        name_in(&self.names, ui)
    }

    /// Whether it offers a choice of language (two or more).
    pub fn has_languages(&self) -> bool {
        self.languages.len() > 1
    }
}

/// Whether `pool`, with `values` chosen and the game's language `game`,
/// says song select's intro (or the line it falls back to) in each of
/// two or more languages it offers, that language chosen alone.
pub fn sample_in_each_language(pool: &Pool, values: &Values, game: &str) -> bool {
    pool.languages.len() > 1
        && pool.languages.iter().all(|tag| {
            let mut values = values.clone();
            values.insert(LANGUAGE.into(), Value::Text(tag.clone()));
            let lines = pool.resolve(&values, game).lines;
            Line::SelectMusicIntro
                .chain()
                .into_iter()
                .find_map(|l| lines.get(&l.folder()))
                .is_some_and(|f| !f.is_empty())
        })
}

/// The key an announcer's voice is known by with the player's choices:
/// a voice of another key is loaded anew (song select's, kept for the
/// session).
pub fn voice_key(key: &str, values: &Values, game: &str) -> String {
    let values: Vec<String> = values.iter().map(|(k, v)| format!("{k}={v:?}")).collect();
    format!("{key}|{}|{game}", values.join(","))
}
