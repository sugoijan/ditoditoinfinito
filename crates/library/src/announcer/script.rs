//! A pack's `announcer.lua` (plan `announcers`, "A pack's
//! script"): run once when its sounds are chosen, on the sandboxed Lua
//! (`ddi_lua`, Lua 5.1's globals and nothing that reaches outside), it
//! builds the pack's pool of takes ([`super::pool::Pool`]) and returns
//! it. Nothing scripted runs during a play: the session speaks the pool
//! as it speaks any pack's lines. A script that fails (an error, its fuel
//! or memory spent, a take of a file the pack lacks or of a line the game
//! does not know) is refused whole, and the pack's folders speak instead.
//!
//! ```lua
//! local pack = Announcer.pack()
//! pack:take("shared/awesome.ogg", {
//!   events = { "gameplay 100 combo", "evaluation cheer" },
//!   lang = "en",
//! })
//! pack:take("en/gameplay 200 combo/damn.ogg", { tags = { "profanity" } })
//! pack:tag("profanity", { label = "Profanity", default = true })
//! pack:languages({ "en", "ja" }, { mixed = true })
//! return pack
//! ```
//!
//! Since round S7a (plan `announcer-revamp`, section 2.10) a take may
//! carry a sense (`sense = "neutral"`) and conditions (`when = {
//! combo_at_least = 200 }`, the vocabulary `ddi_voice_director::when`),
//! and `pack:line(folder, { class = "event", sense = "neutral" })` gives
//! a whole line a class and a sense of the pack's. They are plain data
//! the run leaves, read and checked here; nothing of them runs in Lua
//! after the load, and a word or value the game does not know refuses
//! the script as any other mistake does.
//!
//! What a script reads: the pack's sound files (`Announcer.files()`,
//! sorted, `Announcer.files("en/")` those under a folder), its
//! parameters' values as `announcer.ini` declares them
//! (`Announcer.param(name)`, the Language's the tag chosen or `mixed`,
//! nothing for Same as game language) and the game's language
//! (`Announcer.language()`); nothing of the player, the play or anything
//! outside the pack.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

use ddi_lua::lunita::{Table, Value};
use ddi_lua::{Budget, Outcome, Settings, Vm};
use ddi_noteskin::params::{Value as ParamValue, Values};

use super::Line;
use super::pool::{LineMark, MAX_LANGUAGES, Tag, Take, is_language, language_tag};
use crate::path::RelPathBuf;
use ddi_voice_director::when::Given;
use ddi_voice_director::{Class, Sense, When};

/// The file a pack's script is.
pub const SCRIPT: &str = "announcer.lua";
/// A script's source, at most, in bytes.
pub const MAX_SOURCE: usize = 64 << 10;
/// Fuel a script's one run may spend: what decides whether it runs, the
/// same on every device (plan `lua`, "Slowness is not the
/// skin's", round LT, applied to announcers in round SF). About a quarter
/// of a second of the fork's dearest work (0.25 µs a fuel) on a desktop.
pub const FUEL: u64 = 1_000_000;
/// Bytes a script's VM may hold.
pub const MEMORY: usize = 4 << 20;
/// Its longest string.
const STRING_LEN: usize = 64 << 10;
/// Seconds a run on a thread that must not be held ([`Hold::Short`]: the
/// UI's, where Options and the announcer studio read a pack) may take,
/// where the shell gives a clock ([`set_host`]): what every run held
/// before round SF, kept there so that a hostile script holds that thread
/// no longer than it did. A stop of it is the clock's
/// ([`Cause::Clock`]): never held against the script, and the next
/// resolution tries it again.
pub const HOLD: f64 = 0.25;

/// Seconds of Lua a run that may take its time ([`Hold::Own`], a thread
/// of its own; [`run_in_turns`], the host's turn between slices) may take
/// whatever its fuel: only a far backstop, for a cost the fuel would not
/// see. [`FUEL`] at the fork's dearest work is 0.25 s on a desktop and
/// 25 s on a device a hundred times slower; an honest pack's script
/// spends a small part of it. A stop of it is the clock's too.
pub const BACKSTOP: f64 = 60.0;

/// In turns ([`run_in_turns`]): the host's turn once a slice has run this
/// long (a skin's load's, `ddi_noteskin::lua::LOAD_TURN`), or
/// [`SLICE`] fuel, whichever first; the most such a run holds the host's
/// thread at a time, and one step (a thousand fuel) over.
pub const TURN: f64 = ddi_noteskin::lua::LOAD_TURN;

/// In turns: the fuel of a slice at most (`ddi_noteskin::lua::LOAD_SLICE`).
pub const SLICE: u64 = ddi_noteskin::lua::LOAD_SLICE;

/// Why a run stopped, as far as holding it against the script goes: a
/// skin's Lua's rule, `ddi_noteskin::stops` (`lua-strikes-v1`).
pub use ddi_noteskin::stops::Cause;

/// How long a run may hold its thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    /// A thread that must not be held: [`HOLD`] at most.
    Short,
    /// A thread of its own: its fuel decides, [`BACKSTOP`] behind it.
    Own,
}

/// Why a script was refused, and by what.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stop {
    pub why: String,
    pub cause: Cause,
}

impl Stop {
    /// What the script is or did.
    fn script(why: impl Into<String>) -> Stop {
        Stop {
            why: why.into(),
            cause: Cause::Skin,
        }
    }

    /// Whether the refusal is the script's (an error, its fuel, its
    /// memory, what it built): it stands. A stop of the clock alone
    /// ([`Cause::Clock`]) does not: its folders speak for that resolution
    /// and the next tries the script again.
    pub fn stands(&self) -> bool {
        self.cause == Cause::Skin
    }
}

impl std::fmt::Display for Stop {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.why)
    }
}
/// Takes a pool may hold, at most.
pub const MAX_TAKES: usize = 8000;
/// Lines a take may be said for, at most.
pub const MAX_EVENTS: usize = 64;
/// Tags a take may carry, and switchable tags a pack may declare.
pub const MAX_TAGS: usize = 16;
/// Characters of a tag's name (letters, digits, `_`, `-`).
pub const MAX_TAG_NAME: usize = 24;
/// What a take's weight may be, at most.
pub const MAX_WEIGHT: f64 = 100.0;
/// Lines a script may give a class or a sense of its own (`pack:line`).
pub const MAX_LINE_MARKS: usize = 256;
/// Conditions a take's `when` may hold, at most (the vocabulary's words).
pub const MAX_CONDITIONS: usize = ddi_voice_director::when::WORDS.len();

/// The prelude a script runs inside: `Announcer`, the pack it builds,
/// and the pool handed back as records (`take`, `tag`, `languages`,
/// `line`, the fields apart by NUL, a list's items by US, a condition's
/// word, type and values by RS) that Rust reads strictly.
const PRELUDE: &str = r#"
local script, files, values, game = ...
local concat, ipairs, pairs, type, tostring, error, setmetatable, select =
  table.concat, ipairs, pairs, type, tostring, error, setmetatable, select
local SEP, LIST, RS = "\0", "\31", "\30"
local function str(v, what)
  if type(v) ~= "string" then error(what .. " is not a string", 3) end
  return v
end
-- A word or a list's item: a string holding none of the records'
-- separators, never empty.
local function item(v, what)
  str(v, what)
  if v == "" then error(what .. " is empty", 3) end
  if v:find("[%z\30\31]") then error(what .. " holds a character no word may", 3) end
  return v
end
local function strings(v, what)
  if v == nil then return {} end
  if type(v) == "string" then return { item(v, what) } end
  if type(v) ~= "table" then error(what .. " is not a list", 3) end
  local out = {}
  for i, s in ipairs(v) do out[i] = item(s, what) end
  return out
end
local function word(v, what)
  if v == nil then return "" end
  return item(v, what)
end
local function conditions(w)
  if w == nil then return "" end
  if type(w) ~= "table" then error("a take's when is not a table", 3) end
  local out = {}
  for k, v in pairs(w) do
    if type(k) ~= "string" then error("a take's when names a condition that is not a word", 3) end
    item(k, "a take's when")
    local t, given = type(v), nil
    if t == "number" then given = { k, "n", tostring(v) }
    elseif t == "string" then given = { k, "s", item(v, k) }
    elseif t == "boolean" then given = { k, "b", v and "1" or "0" }
    elseif t == "table" then
      given = { k, "l" }
      for _, s in ipairs(v) do
        if type(s) ~= "string" then given = { k, "?" } break end
        given[#given + 1] = item(s, k)
      end
    else given = { k, "?" } end
    out[#out + 1] = concat(given, RS)
  end
  return concat(out, LIST)
end
local takes, tags, lines, langs, made = {}, {}, {}, nil, nil
local Pack = {}
Pack.__index = Pack
function Pack:take(file, o)
  str(file, "a take's file")
  if o == nil then o = {} end
  if type(o) ~= "table" then error("a take's options are not a table", 2) end
  local w = o.weight
  if w ~= nil and type(w) ~= "number" then error("a take's weight is not a number", 2) end
  if o.lang ~= nil then item(o.lang, "a take's language") end
  takes[#takes + 1] = concat({ "take", file, concat(strings(o.events, "an event"), LIST),
    o.lang or "", concat(strings(o.tags, "a tag"), LIST), tostring(w or 1),
    conditions(o.when), word(o.sense, "a take's sense") }, SEP)
  return self
end
function Pack:line(folder, o)
  str(folder, "a line's folder")
  if o == nil then o = {} end
  if type(o) ~= "table" then error("a line's options are not a table", 2) end
  lines[#lines + 1] = concat({ "line", folder, word(o.class, "a line's class"),
    word(o.sense, "a line's sense") }, SEP)
  return self
end
function Pack:tag(name, o)
  str(name, "a tag's name")
  if o == nil then o = {} end
  if type(o) ~= "table" then error("a tag's options are not a table", 2) end
  local default = o.default
  if default == nil then default = true end
  if default == "on" then default = true elseif default == "off" then default = false end
  if type(default) ~= "boolean" then error("a tag's default is true or false", 2) end
  tags[#tags + 1] = concat({ "tag", name, o.label == nil and name or str(o.label, "a tag's label"),
    default and "1" or "0" }, SEP)
  return self
end
function Pack:languages(list, o)
  if o ~= nil and type(o) ~= "table" then error("the languages' options are not a table", 2) end
  langs = concat({ "languages", concat(strings(list, "a language"), LIST),
    (o and o.mixed) and "1" or "0" }, SEP)
  return self
end
Announcer = {
  pack = function()
    if made == nil then made = setmetatable({}, Pack) end
    return made
  end,
  files = function(prefix)
    local out = {}
    for _, f in ipairs(files) do
      if prefix == nil or f:sub(1, #prefix) == prefix then out[#out + 1] = f end
    end
    return out
  end,
  param = function(name) return values[name] end,
  language = function() return game end,
}
local result = script()
if made == nil or result ~= made then
  error("announcer.lua must return its pack (Announcer.pack())", 0)
end
local out = {}
for i = 1, #takes do out[#out + 1] = takes[i] end
for i = 1, #tags do out[#out + 1] = tags[i] end
for i = 1, #lines do out[#out + 1] = lines[i] end
if langs then out[#out + 1] = langs end
return out
"#;

/// What a script built.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scripted {
    pub takes: Vec<Take>,
    pub tags: Vec<Tag>,
    /// The languages it offers, in order, and whether mixed (`None`: it
    /// did not say).
    pub languages: Option<(Vec<String>, bool)>,
    /// The classes and senses it gives its lines (`pack:line`, round
    /// S7a), in the order given.
    pub lines: Vec<(Line, LineMark)>,
    /// The files it takes twice for one line with another `when`, sense
    /// or tags (round FD, item 1): kept, each take its own, and said.
    pub twice: Vec<super::pool::Twice>,
}

/// The shell's clock and a seed only it knows, for scripts' runs: the
/// deadline behind the fuel, and the hashing a script cannot aim
/// collisions at (`ddi_lua::Settings::hash_seed`). Without them (tests)
/// fuel alone bounds a run.
static CLOCK: OnceLock<fn() -> f64> = OnceLock::new();
static SEED: AtomicU64 = AtomicU64::new(0);

/// Gives scripts' runs the shell's clock (seconds) and a seed of its
/// randomness; once a run of the game.
pub fn set_host(now: fn() -> f64, seed: u64) {
    let _ = CLOCK.set(now);
    SEED.store(seed, Ordering::Relaxed);
}

/// Whether `s` is a tag's name: letters, digits, `_` and `-`, at most
/// [`MAX_TAG_NAME`].
pub fn is_tag(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= MAX_TAG_NAME
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// Runs `source` over the pack's sound files `files` (paths in it), its
/// parameters' `values` and the game's language `game`, holding its
/// thread as `hold` says; what it built, or why it was refused.
pub fn run(
    source: &str,
    files: &[String],
    values: &Values,
    game: &str,
    hold: Hold,
) -> Result<Scripted, Stop> {
    let clock = CLOCK.get().copied();
    let mut now = move || clock.map_or(0.0, |c| c());
    let now = clock.is_some().then_some(&mut now as &mut dyn FnMut() -> f64);
    run_on(source, files, values, game, hold, now)
}

/// [`run`] in turns (round SF, as a skin's load runs where the host gives
/// turns): a slice of [`SLICE`] fuel or [`TURN`] seconds, then `pause`
/// (the host's turn) and the next, until it ends, its [`FUEL`] is spent
/// or [`BACKSTOP`] passes. For the web's page, which must not be held.
pub async fn run_in_turns<F: std::future::Future<Output = ()>>(
    source: &str,
    files: &[String],
    values: &Values,
    game: &str,
    pause: impl FnMut() -> F,
) -> Result<Scripted, Stop> {
    let clock = CLOCK.get().copied();
    let mut now = move || clock.map_or(0.0, |c| c());
    let now = clock.is_some().then_some(&mut now as &mut dyn FnMut() -> f64);
    run_turns_on(source, files, values, game, now, pause).await
}

/// The VM a run of `source` runs on, and its task started.
fn begin(
    source: &str,
    files: &[String],
    values: &Values,
    game: &str,
    seed: u64,
) -> Result<(Vm, ddi_lua::Task), Stop> {
    if source.len() > MAX_SOURCE {
        return Err(Stop::script(format!(
            "{SCRIPT} is longer than {} KB",
            MAX_SOURCE >> 10
        )));
    }
    let mut vm = Vm::new(Settings {
        memory: MEMORY,
        string_len: STRING_LEN,
        source_len: MAX_SOURCE,
        random_seed: 0,
        hash_seed: seed,
        ..Settings::default()
    });
    let prelude = vm
        .load("=announcer prelude", PRELUDE.as_bytes())
        .map_err(|e| Stop::script(e.to_string()))?;
    let script = vm
        .load(&format!("@{SCRIPT}"), source.as_bytes())
        .map_err(|e| Stop::script(e.to_string()))?;
    let task = vm.start(&prelude, |ctx| {
        let list = Table::new(&ctx);
        for (i, f) in files.iter().enumerate() {
            let _ = list.set(ctx, i as i64 + 1, ctx.intern(f.as_bytes()));
        }
        let params = Table::new(&ctx);
        for (name, v) in values {
            let v: Value = match v {
                ParamValue::Bool(b) => Value::Boolean(*b),
                ParamValue::Number(n) => Value::Number(*n),
                ParamValue::Text(t) => Value::String(ctx.intern(t.as_bytes())),
            };
            let _ = params.set(ctx, ctx.intern(name.as_bytes()), v);
        }
        vec![
            Value::Function(ctx.fetch(&script)),
            Value::Table(list),
            Value::Table(params),
            Value::String(ctx.intern(game.as_bytes())),
        ]
    });
    Ok((vm, task))
}

/// A run's end: what it built, or why it stopped.
fn ended(
    vm: &mut Vm,
    task: &ddi_lua::Task,
    outcome: Outcome,
    files: &[String],
) -> Result<Scripted, Stop> {
    match outcome {
        Outcome::Done => {}
        Outcome::Paused => return Err(Stop::script(format!("{SCRIPT} used too much fuel"))),
        Outcome::Failed(f) => {
            return Err(Stop {
                why: f.to_string(),
                cause: Cause::of(&f),
            });
        }
    }
    let records: Vec<Vec<u8>> = {
        let results = task.results().to_vec();
        vm.lua()
            .enter(|ctx| {
                let Some(Value::Table(t)) = results.first().map(|r| ctx.fetch(r)) else {
                    return Err("its prelude returned nothing".to_string());
                };
                let mut out = Vec::new();
                for i in 1.. {
                    match t.get_value(ctx, i) {
                        Value::Nil => break,
                        Value::String(s) => out.push(s.as_bytes().to_vec()),
                        _ => return Err("its prelude returned something else".to_string()),
                    }
                    if out.len() > MAX_TAKES + MAX_TAGS + MAX_LINE_MARKS + 1 {
                        return Err(format!("more than {MAX_TAKES} takes"));
                    }
                }
                Ok(out)
            })
            .map_err(Stop::script)?
    };
    read(&records, files).map_err(Stop::script)
}

/// [`run`] on the clock `now` (none: fuel alone).
fn run_on(
    source: &str,
    files: &[String],
    values: &Values,
    game: &str,
    hold: Hold,
    now: Option<&mut dyn FnMut() -> f64>,
) -> Result<Scripted, Stop> {
    let (mut vm, mut task) = begin(source, files, values, game, SEED.load(Ordering::Relaxed))?;
    let mut zero = || 0.0;
    let has_clock = now.is_some();
    let now: &mut dyn FnMut() -> f64 = match now {
        Some(n) => n,
        None => &mut zero,
    };
    let limit = match hold {
        Hold::Short => HOLD,
        Hold::Own => BACKSTOP,
    };
    let deadline = if has_clock { now() + limit } else { f64::INFINITY };
    let outcome = vm.run(&mut task, Budget { fuel: FUEL, deadline }, now);
    ended(&mut vm, &task, outcome, files)
}

/// [`run_in_turns`] on the clock `now` (none: fuel alone, a turn every
/// [`SLICE`]).
async fn run_turns_on<F: std::future::Future<Output = ()>>(
    source: &str,
    files: &[String],
    values: &Values,
    game: &str,
    now: Option<&mut dyn FnMut() -> f64>,
    mut pause: impl FnMut() -> F,
) -> Result<Scripted, Stop> {
    let (mut vm, mut task) = begin(source, files, values, game, SEED.load(Ordering::Relaxed))?;
    let mut zero = || 0.0;
    let has_clock = now.is_some();
    let now: &mut dyn FnMut() -> f64 = match now {
        Some(n) => n,
        None => &mut zero,
    };
    let deadline = if has_clock { now() + BACKSTOP } else { f64::INFINITY };
    let mut left = FUEL;
    loop {
        let pause_at = if has_clock { now() + TURN } else { f64::INFINITY };
        let before = task.fuel_used();
        let outcome = vm.run_until(
            &mut task,
            Budget {
                fuel: left.min(SLICE),
                deadline,
            },
            pause_at,
            &mut *now,
        );
        left = left.saturating_sub(task.fuel_used().saturating_sub(before));
        match outcome {
            Outcome::Paused if left > 0 => pause().await,
            outcome => return ended(&mut vm, &task, outcome, files),
        }
    }
}

/// The records a run handed back, read and checked.
fn read(records: &[Vec<u8>], files: &[String]) -> Result<Scripted, String> {
    let known: BTreeSet<&str> = files.iter().map(String::as_str).collect();
    let mut out = Scripted::default();
    // Each line's files taken so far, with the take that first took each:
    // a file taken again for one of its lines with other marks or tags is
    // two takes, each its own (round FD, item 1; refused whole since
    // review 5 until then, its marks once merged unseen), and said.
    let mut taken: BTreeMap<(&str, Line), usize> = BTreeMap::new();
    for record in records {
        let record = std::str::from_utf8(record).map_err(|_| "a name is not UTF-8".to_string())?;
        let fields: Vec<&str> = record.split('\0').collect();
        let list = |s: &str| -> Vec<String> {
            s.split('\u{1f}')
                .filter(|p| !p.is_empty())
                .map(str::to_string)
                .collect()
        };
        match fields.as_slice() {
            ["take", file, events, lang, tags, weight, when, sense] => {
                let mut t = take(&known, file, &list(events), lang, &list(tags), weight)?;
                t.when = conditions(when).map_err(|e| format!("{file}: {e}"))?;
                t.sense = read_sense(sense).map_err(|e| format!("{file}: {e}"))?;
                if let Some(&file) = known.get(file) {
                    for &line in &t.events {
                        let first = *taken.entry((file, line)).or_insert(out.takes.len());
                        let Some(f) = out.takes.get(first) else {
                            continue;
                        };
                        let (tags, when, sense) = (
                            f.tags.iter().collect::<BTreeSet<_>>()
                                != t.tags.iter().collect::<BTreeSet<_>>(),
                            f.when != t.when,
                            f.sense != t.sense,
                        );
                        if !(tags || when || sense) {
                            continue;
                        }
                        match out
                            .twice
                            .iter_mut()
                            .find(|w| w.file == file && w.line == line)
                        {
                            Some(w) => {
                                w.tags |= tags;
                                w.when |= when;
                                w.sense |= sense;
                            }
                            None => out.twice.push(super::pool::Twice {
                                file: file.to_string(),
                                line,
                                tags,
                                when,
                                sense,
                            }),
                        }
                    }
                }
                out.takes.push(t);
                if out.takes.len() > MAX_TAKES {
                    return Err(format!("more than {MAX_TAKES} takes"));
                }
            }
            ["tag", name, label, default] => {
                if !is_tag(name) {
                    return Err(format!("\"{}\" is not a tag's name", cut(name)));
                }
                if out.tags.iter().any(|t| t.name == *name) {
                    return Err(format!("tag {name} is declared twice"));
                }
                if out.tags.len() == MAX_TAGS {
                    return Err(format!("more than {MAX_TAGS} tags"));
                }
                out.tags.push(Tag {
                    name: name.to_string(),
                    label: label
                        .chars()
                        .take(ddi_noteskin::params::MAX_LABEL)
                        .collect(),
                    default: *default == "1",
                });
            }
            ["line", folder, class, sense] => {
                let line = Line::parse(folder)
                    .ok_or_else(|| format!("\"{}\" is not a line", cut(folder)))?;
                if out.lines.iter().any(|(l, _)| *l == line) {
                    return Err(format!("line {folder} is given twice"));
                }
                if out.lines.len() == MAX_LINE_MARKS {
                    return Err(format!("more than {MAX_LINE_MARKS} lines given"));
                }
                let mark = LineMark {
                    class: read_class(class).map_err(|e| format!("{folder}: {e}"))?,
                    sense: read_sense(sense).map_err(|e| format!("{folder}: {e}"))?,
                };
                out.lines.push((line, mark));
            }
            ["languages", langs, mixed] => {
                let mut tags = Vec::new();
                for l in list(langs) {
                    if !is_language(&l) {
                        return Err(format!("\"{}\" is not a language's tag", cut(&l)));
                    }
                    let l = language_tag(&l);
                    if !tags.contains(&l) {
                        tags.push(l);
                    }
                }
                if tags.len() > MAX_LANGUAGES {
                    return Err(format!("more than {MAX_LANGUAGES} languages"));
                }
                out.languages = Some((tags, *mixed == "1"));
            }
            _ => return Err("a name holds a character no name may".to_string()),
        }
    }
    // A switchable tag no take carries is no row; one a take carries is
    // only switchable when declared.
    Ok(out)
}

/// `s`, cut for a message.
fn cut(s: &str) -> String {
    s.chars().take(48).collect()
}

/// A sense's word (`praise`, `bad_news`, `neutral`, [`Sense::word`];
/// none: not given).
pub fn read_sense(word: &str) -> Result<Option<Sense>, String> {
    if word.is_empty() {
        return Ok(None);
    }
    match Sense::ALL.into_iter().find(|s| s.word() == word) {
        Some(s) => Ok(Some(s)),
        None => Err(format!(
            "sense \"{}\" is not praise, bad_news or neutral",
            cut(word)
        )),
    }
}

/// A class's word (`urgent`, `outcome`, `event`, `remark`,
/// [`Class::word`]; none: not given). Never the opening class: it is the
/// play's start's alone (plan `announcer-revamp`, section 2.3).
pub fn read_class(word: &str) -> Result<Option<Class>, String> {
    match Class::ALL.into_iter().find(|c| c.word() == word) {
        Some(Class::Opening) => Err("class opening is the play's start's alone".to_string()),
        Some(c) => Ok(Some(c)),
        None if word.is_empty() => Ok(None),
        None => Err(format!(
            "class \"{}\" is not urgent, outcome, event or remark",
            cut(word)
        )),
    }
}

/// A class as a script writes it ([`Class::word`]; never the opening
/// class's: a remark's).
pub fn class_word(class: Class) -> &'static str {
    match class {
        Class::Opening => Class::Remark.word(),
        c => c.word(),
    }
}

/// A take's `when` as its run left it: each condition's word, type
/// (`n` a number, `s` a word, `b` true or false, `l` a list of words,
/// `?` anything else) and values, apart by RS, the conditions by US;
/// read through the vocabulary ([`When::read`]). None given: none.
fn conditions(record: &str) -> Result<Option<When>, String> {
    if record.is_empty() {
        return Ok(None);
    }
    let mut given = Vec::new();
    for item in record.split('\u{1f}') {
        let parts: Vec<&str> = item.split('\u{1e}').collect();
        let (word, value) = match parts.as_slice() {
            [word, "n", n] => (word, n.parse().map_or(Given::Other, Given::Number)),
            [word, "s", s] => (word, Given::Text((*s).to_string())),
            [word, "b", b] => (word, Given::Bool(*b == "1")),
            [word, "l", rest @ ..] => (
                word,
                Given::Texts(rest.iter().map(|s| (*s).to_string()).collect()),
            ),
            [word, ..] => (word, Given::Other),
            [] => return Err("when: a condition is empty".to_string()),
        };
        given.push(((*word).to_string(), value));
        if given.len() > MAX_CONDITIONS {
            return Err(format!("when: more than {MAX_CONDITIONS} conditions"));
        }
    }
    let when = When::read(&given)?;
    Ok((!when.is_always()).then_some(when))
}

/// A take, checked: its file one of the pack's, each event a line the
/// game knows (its folder's where it names none), its language a tag
/// (its first folder's where it names none and that is one), its tags
/// names.
fn take(
    known: &BTreeSet<&str>,
    file: &str,
    events: &[String],
    lang: &str,
    tags: &[String],
    weight: &str,
) -> Result<Take, String> {
    if !known.contains(file) {
        return Err(format!("\"{}\" is no sound of this pack", cut(file)));
    }
    let path = RelPathBuf::from(file);
    let mut lines = Vec::new();
    if events.is_empty() {
        let folder = path.parent().file_name().to_string();
        let line = Line::parse(&folder)
            .ok_or_else(|| format!("{file}: names no line, and its folder is none"))?;
        lines.push(line);
    }
    for e in events {
        let line = Line::parse(e).ok_or_else(|| format!("\"{}\" is not a line", cut(e)))?;
        if !lines.contains(&line) {
            lines.push(line);
        }
    }
    if lines.len() > MAX_EVENTS {
        return Err(format!("{file}: more than {MAX_EVENTS} lines"));
    }
    let lang = if lang.is_empty() {
        file.split('/')
            .next()
            .filter(|first| file.contains('/') && is_language(first))
            .map(language_tag)
    } else if is_language(lang) {
        Some(language_tag(lang))
    } else {
        return Err(format!("\"{}\" is not a language's tag", cut(lang)));
    };
    if tags.len() > MAX_TAGS {
        return Err(format!("{file}: more than {MAX_TAGS} tags"));
    }
    if let Some(t) = tags.iter().find(|t| !is_tag(t)) {
        return Err(format!("\"{}\" is not a tag's name", cut(t)));
    }
    let weight: f64 = weight
        .parse()
        .ok()
        .filter(|w: &f64| w.is_finite() && (0.0..=MAX_WEIGHT).contains(w))
        .ok_or_else(|| format!("{file}: a weight is from 0 to {MAX_WEIGHT}"))?;
    Ok(Take {
        file: path,
        events: lines,
        lang,
        tags: tags.to_vec(),
        weight,
        sense: None,
        when: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    /// A clock of a slow device: 10 ms each time the VM looks at it (after
    /// every step of a thousand fuel, 10 µs a fuel: forty times the
    /// fork's dearest work).
    fn slow() -> impl FnMut() -> f64 {
        let mut t = 0.0;
        move || {
            t += 0.01;
            t
        }
    }

    /// Review 5 (packs P1, refuted): a script that takes its sounds in
    /// the order of `pairs` gives the same order of takes under any hash
    /// seed (each run of the game has its own): the fork's tables walk
    /// their keys in the order they were first set, whatever the seed,
    /// after removals too and from a table's constructor.
    #[test]
    fn a_scripts_order_by_pairs_is_the_same_from_seed_to_seed() {
        let files: Vec<String> = (0..40)
            .map(|i| format!("en/gameplay ready/{i}.ogg"))
            .collect();
        let by = |walk: &str, seed: u64| {
            let source = format!(
                "local pack = Announcer.pack()\n\
                 local listed = {{ ['en/gameplay ready/7.ogg'] = {{}}, x = 1, [3] = 2 }}\n\
                 for i, f in ipairs(Announcer.files()) do listed[f] = {{}} listed[i * 7] = i end\n\
                 for i = 1, 40, 3 do listed[i * 7] = nil listed['en/gameplay ready/' .. i .. '.ogg'] = nil end\n\
                 listed.x = nil\n\
                 for i = 1, 40, 6 do listed['en/gameplay ready/' .. i .. '.ogg'] = {{}} end\n\
                 {walk}\n\
                 return pack"
            );
            let (mut vm, mut task) = begin(&source, &files, &Values::new(), "en", seed).unwrap();
            let budget = Budget {
                fuel: FUEL,
                deadline: f64::INFINITY,
            };
            let outcome = vm.run(&mut task, budget, &mut || 0.0);
            let made = ended(&mut vm, &task, outcome, &files).unwrap();
            made.takes
                .iter()
                .map(|t| t.file.to_string())
                .collect::<Vec<_>>()
        };
        let walk =
            "for f, o in pairs(listed) do if type(f) == 'string' then pack:take(f, o) end end";
        let seeds = [0, 1, 2, 3, 0x9e37_79b9_7f4a_7c15, u64::MAX, 1 << 63, 12345];
        let orders: BTreeSet<Vec<String>> = seeds.iter().map(|&seed| by(walk, seed)).collect();
        assert_eq!(orders.len(), 1, "{orders:?}");
        assert!(orders.iter().all(|o| o.len() > 20));
    }

    const HONEST: &str = "local n = 0 for i = 1, 20000 do n = n + i end return Announcer.pack()";
    const ENDLESS: &str = "while true do end";

    /// Drives `f` to its end, each pause ready at once.
    fn block_on<T>(f: impl std::future::Future<Output = T>) -> T {
        let mut f = std::pin::pin!(f);
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        loop {
            if let std::task::Poll::Ready(v) = f.as_mut().poll(&mut cx) {
                return v;
            }
        }
    }

    /// A pause that counts the turns given.
    fn counted(turns: &Rc<Cell<u32>>) -> impl FnMut() -> std::future::Ready<()> + use<> {
        let turns = turns.clone();
        move || {
            turns.set(turns.get() + 1);
            std::future::ready(())
        }
    }

    /// Round SF (round LT's rule): on a slow device an honest script is
    /// not refused by the clock: its fuel decides, the same everywhere,
    /// on a thread of its own and in turns. On a thread that must not be
    /// held the clock still stops it at [`HOLD`], and that stop is the
    /// clock's: it does not stand, and the next resolution tries again.
    #[test]
    fn an_honest_script_on_a_slow_device_is_not_refused() {
        let mut clock = slow();
        let r = run_on(HONEST, &[], &Values::new(), "en", Hold::Own, Some(&mut clock));
        assert!(r.is_ok(), "{r:?}");
        assert!(clock() > HOLD, "it took the slow device longer than {HOLD} s");
        let mut clock = slow();
        let turns = Rc::new(Cell::new(0));
        let r = block_on(run_turns_on(
            HONEST,
            &[],
            &Values::new(),
            "en",
            Some(&mut clock),
            counted(&turns),
        ));
        assert!(r.is_ok(), "{r:?}");
        assert!(turns.get() > 1, "the host had its turns");
        let mut clock = slow();
        let stop = run_on(HONEST, &[], &Values::new(), "en", Hold::Short, Some(&mut clock))
            .unwrap_err();
        assert_eq!(stop.cause, Cause::Clock, "{stop:?}");
        assert!(!stop.stands());
    }

    /// Round SF: a script that loops forever is stopped by its fuel, the
    /// same on every device, and that refusal stands. On a thread of its
    /// own it holds it for its whole fuel; in turns, no slice runs more
    /// than [`SLICE`] fuel (the most it holds the host's thread at a time:
    /// that, or [`TURN`] and a step, whichever first), [`FUEL`] /
    /// [`SLICE`] slices in all; on a thread that must not be held, the
    /// sooner of its fuel and [`HOLD`] (on a slow device the clock's, as
    /// before). The times printed are this machine's
    /// (`-- --nocapture`).
    #[test]
    fn a_script_that_loops_forever_is_stopped_by_its_fuel() {
        let started = std::time::Instant::now();
        let mut real = move || started.elapsed().as_secs_f64();
        let t0 = real();
        let stop = run_on(ENDLESS, &[], &Values::new(), "en", Hold::Own, Some(&mut real))
            .unwrap_err();
        let own = real() - t0;
        assert_eq!(stop, Stop::script(format!("{SCRIPT} used too much fuel")));
        assert!(stop.stands());
        let t0 = real();
        let stop = run_on(ENDLESS, &[], &Values::new(), "en", Hold::Short, Some(&mut real))
            .unwrap_err();
        let short = real() - t0;
        assert!(stop.stands() || stop.cause == Cause::Clock, "{stop:?}");
        // In turns: the longest a turn held the thread, by the clock.
        let turns = Rc::new(Cell::new(0));
        let longest = Rc::new(Cell::new(0.0f64));
        let last = Rc::new(Cell::new(real()));
        let pause = {
            let (turns, longest, last) = (turns.clone(), longest.clone(), last.clone());
            move || {
                let t = started.elapsed().as_secs_f64();
                longest.set(longest.get().max(t - last.get()));
                last.set(t);
                turns.set(turns.get() + 1);
                std::future::ready(())
            }
        };
        let t0 = real();
        let stop = block_on(run_turns_on(
            ENDLESS,
            &[],
            &Values::new(),
            "en",
            Some(&mut real),
            pause,
        ))
        .unwrap_err();
        let in_turns = real() - t0;
        assert!(stop.stands(), "{stop:?}");
        assert!(turns.get() as u64 >= FUEL / SLICE - 1, "{} turns", turns.get());
        // Without a clock a turn is its slice of fuel: exactly FUEL / SLICE.
        let turns = Rc::new(Cell::new(0));
        let stop = block_on(run_turns_on(ENDLESS, &[], &Values::new(), "en", None, counted(&turns)))
            .unwrap_err();
        assert!(stop.stands());
        assert_eq!(u64::from(turns.get()), FUEL / SLICE - 1);
        eprintln!(
            "an endless script: {own:.3} s on a thread of its own, {short:.3} s on one that \
             must not be held, {in_turns:.3} s in turns, the longest turn {:.4} s",
            longest.get()
        );
    }
}
