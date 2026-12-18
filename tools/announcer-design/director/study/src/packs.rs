//! A pack read as the game reads it: its files found by the library's
//! own scan (`ddi_library::announcer::find_announcers`), its
//! `announcer.ini` and `announcer.lua` read by the library's pool (the
//! script run on the sandboxed Lua), its takes resolved for a language
//! (`Pool::resolve`), and every line's fallbacks from `Line::chain`. Then
//! the director's [`Pack`] from that, with each take's lengths.

use ddi_library::announcer::{self, Line, Origin, Spoken, pool};
use ddi_noteskin::params::{Value, Values};
use ddi_voice_director::{Pack, PackLine, Take};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What the page (or the native builder) hands the scan: every file of
/// the folder or zip chosen, with its bytes, and the text of each
/// `announcer.ini` and `announcer.lua` among them.
#[derive(Deserialize)]
pub struct ScanInput {
    pub files: Vec<(String, u64)>,
    #[serde(default)]
    pub texts: BTreeMap<String, String>,
    /// The name of an announcer at the files' root.
    #[serde(default = "root")]
    pub root: String,
    /// The game's language, for a pack's script and its Language.
    #[serde(default = "english")]
    pub game: String,
}

fn root() -> String {
    "root".into()
}

fn english() -> String {
    "en".into()
}

#[derive(Serialize)]
pub struct Scanned {
    pub packs: Vec<Scan>,
    /// Announcers past the library's cap, left out.
    pub left_out: usize,
}

/// One announcer found.
#[derive(Serialize)]
pub struct Scan {
    pub name: String,
    /// Its folder among the files (`""`: their root).
    pub dir: String,
    /// It has an `announcer.ini`.
    pub declared: bool,
    /// It has an `announcer.lua`.
    pub scripted: bool,
    /// Why its script was refused (its folders speak instead).
    pub script_refused: Option<String>,
    pub languages: Vec<String>,
    pub mixed: bool,
    pub tags: Vec<TagOut>,
    pub takes: Vec<TakeOut>,
    /// The lines each choice of language keeps, each with its sounds
    /// (paths among the files): by language (`""` where it offers none,
    /// `mixed` for every language mixed).
    pub resolved: BTreeMap<String, BTreeMap<String, Vec<String>>>,
    /// The classes and senses its script gives its lines (`pack:line`,
    /// round S7a), by line.
    pub line_marks: BTreeMap<String, pool::LineMark>,
    /// Known lines it has folders for that the game does not speak.
    pub unused: Vec<String>,
    /// Folders of sounds no line names.
    pub unknown: Vec<String>,
    pub ignored: usize,
    pub empty: Vec<String>,
    pub sounds_left_out: usize,
}

#[derive(Serialize)]
pub struct TagOut {
    pub name: String,
    pub label: String,
    pub default: bool,
}

/// A take of the pool.
#[derive(Serialize)]
pub struct TakeOut {
    pub file: String,
    pub events: Vec<String>,
    pub lang: Option<String>,
    pub tags: Vec<String>,
    pub weight: f64,
    /// Its sense of the pack's and its conditions (round S7a), where it
    /// has them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sense: Option<ddi_voice_director::Sense>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub when: Option<ddi_voice_director::When>,
}

/// Every line the game knows, for the page's per-line view.
#[derive(Serialize)]
pub struct LineInfo {
    pub id: String,
    /// play, results, menu or battle.
    pub spoken: &'static str,
    /// stepmania, etterna, ours, or draft (a placeholder id of the
    /// draft's, no line yet).
    pub origin: &'static str,
    /// The lines said in its place where a pack lacks it, in order.
    pub fallbacks: Vec<String>,
}

fn join(dir: &str, rel: &str) -> String {
    if dir.is_empty() {
        rel.to_string()
    } else {
        format!("{dir}/{rel}")
    }
}

/// Every line, today's and the draft's placeholders, with their
/// fallbacks: the game's `Line::chain`, the draft's `draft_fallbacks`.
pub fn lines() -> Vec<LineInfo> {
    let mut all = Line::all();
    all.extend((11..=30).map(|n| Line::Combo(n * 100)));
    let draft = ddi_voice_director::draft_fallbacks();
    let mut out: Vec<LineInfo> = all
        .into_iter()
        .map(|l| LineInfo {
            id: l.folder(),
            spoken: match l.spoken() {
                Spoken::Play => "play",
                Spoken::Results => "results",
                Spoken::Menu => "menu",
                Spoken::Battle => "battle",
            },
            origin: match l.origin() {
                Origin::StepMania => "stepmania",
                Origin::Etterna => "etterna",
                Origin::Ours => "ours",
            },
            // Song select's comments of ours fall back in the game on the
            // chart's own by StepMania's rule (`Asked`), which the study
            // has no chart for: the draft's stand-in.
            fallbacks: match l
                .chain()
                .into_iter()
                .skip(1)
                .map(Line::folder)
                .collect::<Vec<_>>()
            {
                none if none.is_empty() => draft.get(&l.folder()).cloned().unwrap_or_default(),
                chain => chain,
            },
        })
        .collect();
    for kind in ddi_voice_director::Rules::default().kinds {
        let Some(id) = kind.line else { continue };
        if out.iter().any(|l| l.id == id) {
            continue;
        }
        out.push(LineInfo {
            spoken: match kind.group {
                ddi_voice_director::Group::Select => "menu",
                ddi_voice_director::Group::Results => "results",
                ddi_voice_director::Group::Battle | ddi_voice_director::Group::StageResults => {
                    "battle"
                }
                ddi_voice_director::Group::Play => "play",
            },
            origin: "draft",
            fallbacks: draft.get(&id).cloned().unwrap_or_default(),
            id,
        });
    }
    // Lines of the draft that no kind names as its own: said for a kind
    // by the moment (round AV5's grade by our own letters), told where
    // their fallback is.
    for (id, fallbacks) in &draft {
        if out.iter().any(|l| &l.id == id) {
            continue;
        }
        let spoken = fallbacks
            .iter()
            .find_map(|f| out.iter().find(|l| &l.id == f).map(|l| l.spoken))
            .unwrap_or("results");
        out.push(LineInfo {
            id: id.clone(),
            spoken,
            origin: "draft",
            fallbacks: fallbacks.clone(),
        });
    }
    out
}

/// The fallbacks of every line, for the director's pack.
pub fn fallbacks() -> BTreeMap<String, Vec<String>> {
    lines()
        .into_iter()
        .filter(|l| !l.fallbacks.is_empty())
        .map(|l| (l.id, l.fallbacks))
        .collect()
}

/// The announcers among the files, each resolved for every language it
/// offers.
pub fn scan(input: &ScanInput) -> Scanned {
    let found = announcer::find_announcers(&input.files, &input.root);
    let packs = found
        .announcers
        .iter()
        .map(|a| {
            let dir = a.dir.as_str().to_string();
            let mut kept = a.kept();
            kept.ini = a
                .declaration
                .as_ref()
                .and_then(|p| input.texts.get(p.as_str()).cloned());
            kept.script = a
                .script
                .as_ref()
                .and_then(|p| input.texts.get(p.as_str()).cloned());
            let (pool, refused) = kept.pool_with(&Values::new(), &input.game);
            let mut resolved = BTreeMap::new();
            let mut choices: Vec<(String, Values)> = pool
                .languages
                .iter()
                .map(|l| {
                    let mut v = Values::new();
                    v.insert(pool::LANGUAGE.into(), Value::Text(l.clone()));
                    (l.clone(), v)
                })
                .collect();
            if pool.mixed {
                let mut v = Values::new();
                v.insert(pool::LANGUAGE.into(), Value::Text(pool::MIXED.into()));
                choices.push((pool::MIXED.into(), v));
            }
            if choices.is_empty() {
                choices.push((String::new(), Values::new()));
            }
            for (key, values) in choices {
                let chosen = pool.resolve(&values, &input.game);
                let lines = chosen
                    .lines
                    .into_iter()
                    .map(|(line, files)| {
                        (line, files.iter().map(|f| join(&dir, f.as_str())).collect())
                    })
                    .collect();
                resolved.insert(key, lines);
            }
            Scan {
                name: kept.display_name("en"),
                declared: kept.ini.is_some(),
                scripted: kept.script.is_some(),
                script_refused: refused,
                languages: pool.languages.clone(),
                mixed: pool.mixed,
                tags: pool
                    .tags
                    .iter()
                    .map(|t| TagOut {
                        name: t.name.clone(),
                        label: t.label.clone(),
                        default: t.default,
                    })
                    .collect(),
                takes: pool
                    .takes
                    .iter()
                    .map(|t| TakeOut {
                        file: join(&dir, t.file.as_str()),
                        events: t.events.iter().map(|l| l.folder()).collect(),
                        lang: t.lang.clone(),
                        tags: t.tags.clone(),
                        weight: t.weight,
                        sense: t.sense,
                        when: t.when.clone(),
                    })
                    .collect(),
                line_marks: pool.lines.iter().map(|(l, m)| (l.folder(), *m)).collect(),
                resolved,
                unused: a.unused.keys().cloned().collect(),
                unknown: a.unknown.keys().cloned().collect(),
                ignored: a.report.ignored,
                empty: a.report.empty.clone(),
                sounds_left_out: a.report.left_out,
                dir,
            }
        })
        .collect();
    Scanned {
        packs,
        left_out: found.left_out,
    }
}

/// What the page asks to make a director's pack of.
#[derive(Deserialize)]
pub struct PackInput {
    pub name: String,
    /// Each line's sounds (paths), as [`Scan::resolved`] has them.
    pub lines: BTreeMap<String, Vec<String>>,
    /// Each sound's length and voiced length, seconds, where known.
    #[serde(default)]
    pub lengths: BTreeMap<String, (f64, f64)>,
    /// StepMania's and Etterna's lines alone (a plain pack of that
    /// layout).
    #[serde(default)]
    pub stepmania_only: bool,
    /// Its script's classes and senses for its lines, as
    /// [`Scan::line_marks`] (round S7a).
    #[serde(default)]
    pub line_marks: BTreeMap<String, pool::LineMark>,
    /// Its takes' senses and conditions by sound (paths, as `lines`'),
    /// as [`Scan::takes`] have them.
    #[serde(default)]
    pub take_marks: BTreeMap<String, pool::TakeMark>,
}

/// A director's pack, and the sounds whose lengths were assumed.
#[derive(Serialize)]
pub struct Made {
    pub pack: Pack,
    pub assumed: Vec<String>,
}

/// The length assumed for a sound not measured: whole, voiced.
pub const ASSUMED: (f64, f64) = (1.6, 1.1);

pub fn make(input: &PackInput) -> Made {
    let mut assumed = Vec::new();
    let mut lines = Vec::new();
    for (id, files) in &input.lines {
        if input.stepmania_only
            && !Line::parse(id)
                .is_some_and(|l| matches!(l.origin(), Origin::StepMania | Origin::Etterna))
        {
            continue;
        }
        let takes = files
            .iter()
            .map(|f| {
                let (length, voiced) = input.lengths.get(f).copied().unwrap_or_else(|| {
                    assumed.push(f.clone());
                    ASSUMED
                });
                let mark = input.take_marks.get(f);
                Take {
                    file: Some(f.clone()),
                    length,
                    voiced,
                    sense: mark.and_then(|m| m.sense),
                    when: mark.and_then(|m| m.when.clone()),
                }
            })
            .collect();
        let mark = input.line_marks.get(id).copied().unwrap_or_default();
        lines.push(PackLine {
            id: id.clone(),
            takes,
            class: mark.class,
            sense: mark.sense,
        });
    }
    Made {
        pack: Pack {
            name: input.name.clone(),
            lines,
            fallbacks: fallbacks(),
        },
        assumed,
    }
}

/// Where a sound's voice ends: the game's own measure (`voice-tail-v0`),
/// the voiced length its length less its tail.
pub fn voiced<C: AsRef<[f32]>>(channels: &[C], rate: u32) -> (f64, f64) {
    let frames = channels.first().map_or(0, |c| c.as_ref().len());
    let length = frames as f64 / f64::from(rate.max(1));
    let tail = announcer::tail::tail(channels, rate);
    (length, (length - tail.max(0.0)).max(0.0))
}
