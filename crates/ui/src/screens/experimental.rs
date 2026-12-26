//! The experimental settings screen (plan `ui-levels`, section 5
//! and stage 4): a page of its own, as `about:config` is a browser's, for
//! the switches that are not for players (`crate::state::experimental`).
//! Reached by its address on the web (`#/experimental`) and a flag on
//! desktop (`--screen experimental`), then from Options → Interface →
//! Troubleshooting at Advanced once it was opened ([`in_options`]); never
//! from a place a newcomer lands on.
//!
//! The page says first what these are (for testing, not needed to play,
//! may break things or go), then each switch under its group: its name,
//! its key, what it does (English data from `experimental.toml`), what it
//! is now against its default (in gold where it differs, and where the
//! page's address gave it for the page alone), how the flags and
//! addresses set it, and Turn on or Turn off with Reset (a size: its
//! choices, the one chosen marked, with Reset); then Reset all and Forget
//! this screen. A change is kept at once, as Options' are. Desktop's
//! cache size shows what the cache folder holds and a Clear now, from
//! the shell's [`CacheHost`]; the logging's entries (a level, desktop's
//! file) what the run's logging is and their actions (open the log
//! folder, copy the last lines: said to be done once the shell says the
//! text is on the clipboard), from the shell's [`LogHost`].
//!
//! [`in_options`]: crate::state::experimental::in_options

use std::cell::RefCell;
use std::rc::Rc;

use ddi_l10n::UiText;
use ddi_l10n::msg::{common, pages as pm};

use super::Env;
use super::data::Platform;
use super::dialog::ConfirmDialog;
use super::page::{
    Action, Block, FedPage, PAGE_CHANGED, PageCall, PageDoc, PageFeed, PageModel, PageScreen,
    PageShell, PageTitle,
};
use crate::message::Message;
use crate::screen::Cx;
use crate::request::{Copying, UiRequest};
use crate::state::experimental::{self as exp, Entry, Kind, Value};
use crate::state::settings::{LogLevel, Settings};

/// The screen's name (the debug state's `screen`).
pub const NAME: &str = "experimental";

/// How the screen keeps a change: the edit made on the settings, which
/// are then kept. [`stored`] for the stored settings; desktop's Options,
/// under which the screen opens, gives its own model's, so that a change
/// here is not undone by the next one made there.
pub type Store = Rc<dyn Fn(&mut dyn FnMut(&mut Settings)) -> Settings>;

/// The stored settings: loaded, edited, saved where the edit changed
/// them (a read writes nothing). Returns them as kept.
pub fn stored() -> Store {
    Rc::new(|edit| {
        let loaded = Settings::load();
        let mut s = loaded.clone();
        edit(&mut s);
        if s != loaded {
            s.save();
        }
        s
    })
}

/// The settings as `store` has them now.
fn current(store: &Store) -> Settings {
    store(&mut |_| {})
}

/// What the shell's cache folder holds, for the cache size's entry
/// (desktop's `ddi_desktop::cache`), measured off the frame.
pub trait CacheHost {
    /// As last measured.
    fn view(&self) -> CacheView;
    /// Moves whenever [`CacheHost::view`] may have changed.
    fn version(&self) -> u64;
    /// Measured again (the page opened).
    fn measure(&self);
    /// Everything not in use removed (Clear now).
    fn clear(&self);
}

/// What the cache folder holds ([`CacheHost::view`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CacheView {
    /// Its bytes, and of them those in use or always kept; `None` until
    /// measured.
    pub measured: Option<(u64, u64)>,
    /// A Clear now under way.
    pub clearing: bool,
    /// What the last Clear now removed, in bytes.
    pub cleared: Option<u64>,
}

/// The shell's logging, for the logging's entries (`ddi_log`,
/// plan `logging`): what it is now, the settings followed, and
/// the entries' actions carried out.
pub trait LogHost {
    /// As it is now.
    fn view(&self) -> LogView;
    /// The settings as kept now followed (the level; desktop's file on or
    /// off), unless the run's own switch goes over them.
    fn follow(&self, settings: &Settings);
    /// Action `id` of an entry's ([`exp::Action`]) carried out; the text
    /// to put on the clipboard where it is a copy (in the press, a
    /// gesture's).
    fn act(&self, id: &str) -> Option<String>;
}

/// What the run's logging is ([`LogHost::view`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LogView {
    /// The run's own switch where it was given, as given (`DDI_LOG=…`,
    /// `log=…`): it goes over the level chosen here.
    pub given: Option<String>,
    /// The file written now, as a path in the cache folder
    /// (`logs/ddi-….001.log`); none where none is written.
    pub file: Option<String>,
}

/// What a button on the page does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Press {
    /// The level `key` set.
    Level(String, LogLevel),
    /// An entry's action.
    Act(&'static exp::Action),
    /// The switch `key` turned on (`true`) or off.
    Turn(String, bool),
    /// The size `key` set to so many gigabytes.
    Size(String, u32),
    /// The choice `key` set to its option of this id.
    Choice(String, &'static str),
    /// The cache folder emptied of what is not in use.
    ClearCache,
    /// The switch `key` back to its default.
    Reset(String),
    ResetAll,
    /// Everything back, and the screen out of Options.
    Forget,
}

/// The press of button `id` on `settings`' page.
pub fn press(id: &str, settings: &Settings) -> Option<Press> {
    if let Some(key) = id.strip_prefix("turn:") {
        let e = exp::entry(key)?;
        let Value::Switch(on) = exp::value(settings, e) else {
            return None;
        };
        return Some(Press::Turn(key.into(), !on));
    }
    if let Some((key, gb)) = id.strip_prefix("size:").and_then(|r| r.rsplit_once(':')) {
        let Kind::Gigabytes { choices, .. } = exp::entry(key)?.kind else {
            return None;
        };
        let gb = gb.parse().ok().filter(|g| choices.contains(g))?;
        return Some(Press::Size(key.into(), gb));
    }
    if let Some((key, name)) = id.strip_prefix("level:").and_then(|r| r.rsplit_once(':')) {
        let Kind::Level { .. } = exp::entry(key)?.kind else {
            return None;
        };
        return Some(Press::Level(key.into(), LogLevel::from_name(name)?));
    }
    if let Some((key, option)) = id.strip_prefix("choice:").and_then(|r| r.rsplit_once(':')) {
        let (option, _) = exp::entry(key)?.kind.option(option)?;
        return Some(Press::Choice(key.into(), option));
    }
    if let Some(action) = id.strip_prefix("act:") {
        return exp::action(action).map(Press::Act);
    }
    if let Some(key) = id.strip_prefix("reset:") {
        return Some(Press::Reset(key.into()));
    }
    match id {
        "clear-cache" => Some(Press::ClearCache),
        "reset-all" => Some(Press::ResetAll),
        "forget" => Some(Press::Forget),
        _ => None,
    }
}

/// `press` made on `s`.
pub fn apply(press: &Press, s: &mut Settings) {
    match press {
        Press::Turn(key, on) => exp::set(s, key, Value::Switch(*on)),
        Press::Size(key, gb) => exp::set(s, key, Value::Gigabytes(*gb)),
        Press::Level(key, l) => exp::set(s, key, Value::Level(*l)),
        Press::Choice(key, id) => exp::set(s, key, Value::Choice(id)),
        // The shell's ([`CacheHost::clear`], [`LogHost::act`]).
        Press::ClearCache | Press::Act(_) => {}
        Press::Reset(key) => exp::reset(s, key),
        Press::ResetAll => exp::reset_all(s),
        Press::Forget => {
            exp::reset_all(s);
            s.experimental_seen = false;
        }
    }
}

/// How this platform opens the page again (Forget this screen's line).
fn way_back(platform: Platform) -> &'static str {
    match platform {
        Platform::Web => "#/experimental",
        Platform::Desktop => "--screen experimental",
    }
}

/// What the page says of the last press.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notice {
    /// The screen forgotten: said at the page's top.
    Forgotten,
    /// An entry's action done: its line under its button.
    Done(&'static exp::Action),
    /// An entry's action whose text the clipboard refused: said there.
    CopyRefused(&'static exp::Action),
}

/// The page on `s` for `platform`; `notice`: what it says of a press;
/// `cache`: what the cache folder holds, where the shell says.
pub fn doc(
    s: &Settings,
    platform: Platform,
    notice: Option<Notice>,
    cache: Option<&CacheView>,
) -> PageDoc {
    doc_with(s, platform, notice, cache, None)
}

/// [`doc`] with the shell's logging (`log`), where it says.
pub fn doc_with(
    s: &Settings,
    platform: Platform,
    notice: Option<Notice>,
    cache: Option<&CacheView>,
    log: Option<&LogView>,
) -> PageDoc {
    let mut b = vec![Block::Note(pm::experimental_warning().into())];
    // The switches' own words are English data (open question 11).
    if ddi_l10n::current().tag != "en" {
        b.push(Block::Muted(pm::experimental_english().into()));
    }
    if notice == Some(Notice::Forgotten) {
        b.push(Block::Text(pm::experimental_forgotten().into()));
    }
    let mut group = None;
    for e in exp::entries(platform) {
        if group != Some(e.group) {
            b.push(Block::Heading(UiText::data(e.group).into()));
            group = Some(e.group);
        }
        match e.kind {
            Kind::Switch { .. } => entry(&mut b, s, e, platform),
            Kind::Gigabytes { default, choices } => size(&mut b, s, e, default, choices, cache),
            Kind::Level { .. } => level(&mut b, s, e, log),
            Kind::Choice { .. } => choice(&mut b, s, e),
        }
        // What the run's logging writes, under the file's switch.
        if e.key == "log.file"
            && let Some(file) = log.and_then(|l| l.file.as_deref())
        {
            b.push(Block::Mono(file.into()));
        }
        actions(&mut b, e, platform, notice);
    }
    b.push(Block::Gap);
    // What Forget does above its button, so that the focus on the page's
    // last button shows it too.
    b.push(Block::Muted(
        pm::experimental_forget_about(UiText::data(way_back(platform))).into(),
    ));
    let any = exp::changed_count(s, platform) > 0;
    b.push(Block::Actions(vec![
        Action::new("reset-all", String::from(pm::experimental_reset_all())).off(!any),
        Action::new("forget", String::from(pm::experimental_forget())),
    ]));
    PageDoc {
        title: PageTitle::new(pm::experimental_title(), pm::experimental_heading()),
        blocks: b,
    }
}

/// `gb` gigabytes as the screens write sizes ("4 GB").
fn gigabytes(gb: u32) -> String {
    ddi_l10n::msg::common::size_gb(f64::from(gb), "no").into()
}

/// Size entry `e`'s blocks: its value against its default, what the
/// cache folder holds (`cache`, the cache size's), its choices with
/// Reset, and Clear now.
fn size(
    b: &mut Vec<Block>,
    s: &Settings,
    e: &Entry,
    default: u32,
    choices: &[u32],
    cache: Option<&CacheView>,
) {
    let Value::Gigabytes(gb) = exp::value(s, e) else {
        return;
    };
    head(b, e, e.play);
    state(b, gb == default, &gigabytes(gb), &gigabytes(default));
    let size = |bytes: u64| super::data::size_text(bytes as f64);
    if let Some(c) = cache {
        b.push(Block::Text(match c.measured {
            Some((used, kept)) => pm::experimental_cache_used(size(used), size(kept)).into(),
            None => pm::experimental_cache_measuring().into(),
        }));
        if c.clearing {
            b.push(Block::Muted(pm::experimental_cache_clearing().into()));
        } else if let Some(freed) = c.cleared {
            b.push(Block::Muted(pm::experimental_cache_cleared(size(freed)).into()));
        }
    }
    let options = choices
        .iter()
        .map(|c| (c.to_string(), gigabytes(*c), *c == gb));
    row(b, e, "size", options, gb == default);
    if let Some(c) = cache {
        b.push(Block::Actions(vec![
            Action::new("clear-cache", String::from(pm::experimental_cache_clear())).off(c.clearing),
        ]));
    }
}

/// Level entry `e`'s blocks: its value against its default, the run's
/// own switch where it goes over it (`log`), its choices with Reset.
fn level(b: &mut Vec<Block>, s: &Settings, e: &Entry, log: Option<&LogView>) {
    let (Value::Level(now), Value::Level(default)) = (exp::value(s, e), e.default()) else {
        return;
    };
    // A level never says it acts on a play.
    head(b, e, false);
    // A level's state is worded as a size's: the value, then its default.
    state(b, now == default, now.name(), default.name());
    if let Some(given) = log.and_then(|l| l.given.as_deref()) {
        b.push(Block::Mono(given.into()));
    }
    let options = LogLevel::ALL.iter().map(|l| {
        let name = l.name();
        (
            name.to_string(),
            String::from(UiText::data(name)),
            *l == now,
        )
    });
    row(b, e, "level", options, now == default);
}

/// Choice entry `e`'s blocks (round E5b): its option against its default
/// (worded as a size's: the option's label, then its default's), its
/// options with Reset, the one chosen drawn as the primary button.
fn choice(b: &mut Vec<Block>, s: &Settings, e: &Entry) {
    let (Value::Choice(now), Kind::Choice { default, options }) = (exp::value(s, e), e.kind) else {
        return;
    };
    let label = |id: &'static str| -> &'static str { e.kind.option(id).map_or(id, |(_, l)| l) };
    head(b, e, e.play);
    state(b, now == default, label(now), label(default));
    let options = options
        .iter()
        .map(|(id, l)| (id.to_string(), String::from(UiText::data(*l)), *id == now));
    row(b, e, "choice", options, now == default);
}

/// Entry `e`'s head: its name, its key, its line, and where `plays` and
/// it acts on a play, the line that says so.
fn head(b: &mut Vec<Block>, e: &Entry, plays: bool) {
    b.push(Block::Subheading(UiText::data(e.name).into()));
    b.push(Block::Mono(e.key.into()));
    b.push(Block::Text(UiText::data(e.line).into()));
    if plays {
        b.push(Block::Note(pm::experimental_plays().into()));
    }
}

/// A valued entry's state, worded as a size's: `now` muted where it is
/// the default (`at_default`), else noted with its `default`.
fn state(b: &mut Vec<Block>, at_default: bool, now: &str, default: &str) {
    b.push(if at_default {
        Block::Muted(pm::experimental_size_default(UiText::data(now)).into())
    } else {
        Block::Note(pm::experimental_size_changed(UiText::data(now), UiText::data(default)).into())
    });
}

/// Entry `e`'s row of `options` (each its id in the button's
/// `kind:key:id`, its label, and whether it is the one in effect, drawn
/// as the primary button), then Reset, off at the default (`at_default`).
fn row(
    b: &mut Vec<Block>,
    e: &Entry,
    kind: &str,
    options: impl Iterator<Item = (String, String, bool)>,
    at_default: bool,
) {
    let mut row: Vec<Action> = options
        .map(|(id, label, now)| {
            let a = Action::new(format!("{kind}:{}:{id}", e.key), label);
            if now { a.primary() } else { a }
        })
        .collect();
    row.push(
        Action::new(format!("reset:{}", e.key), String::from(common::reset())).off(at_default),
    );
    b.push(Block::Actions(row));
}

/// Entry `e`'s actions on `platform`, a row of their own, with what
/// became of the one just pressed (`notice`) under it.
fn actions(b: &mut Vec<Block>, e: &Entry, platform: Platform, notice: Option<Notice>) {
    let row: Vec<Action> = e
        .actions
        .iter()
        .filter(|a| a.on(platform))
        .map(|a| Action::new(format!("act:{}", a.id), String::from(UiText::data(a.label))))
        .collect();
    if !row.is_empty() {
        b.push(Block::Actions(row));
    }
    match notice {
        Some(Notice::Done(a)) if e.actions.contains(a) => {
            b.push(Block::Text(UiText::data(a.done).into()));
        }
        Some(Notice::CopyRefused(a)) if e.actions.contains(a) => {
            b.push(Block::Note(common::copy_refused().into()));
        }
        _ => {}
    }
}

/// Switch entry `e`'s blocks.
fn entry(b: &mut Vec<Block>, s: &Settings, e: &Entry, platform: Platform) {
    let switch = exp::switch(e.key);
    let Value::Switch(on) = exp::value(s, e) else {
        return;
    };
    let Kind::Switch { default } = e.kind else {
        return;
    };
    let given = switch.and_then(|w| w.given());
    let stored = switch.is_some_and(|w| w.stored(s));
    head(b, e, e.play);
    // What it is now: the page's own where an address gave it otherwise
    // than kept, else against its default.
    b.push(match (given.filter(|g| *g != stored), on, on == default) {
        (Some(true), ..) => Block::Note(pm::experimental_given_on().into()),
        (Some(false), ..) => Block::Note(pm::experimental_given_off().into()),
        (None, true, true) => Block::Muted(pm::experimental_on_default().into()),
        (None, false, true) => Block::Muted(pm::experimental_off_default().into()),
        (None, true, false) => Block::Note(pm::experimental_on_changed().into()),
        (None, false, false) => Block::Note(pm::experimental_off_changed().into()),
    });
    // How else it is set, on this platform.
    match platform {
        Platform::Desktop if !e.desktop_flag.is_empty() => b.push(Block::Muted(
            pm::experimental_flag(UiText::data(e.desktop_flag)).into(),
        )),
        Platform::Web if !e.web_address.is_empty() => b.push(Block::Muted(
            pm::experimental_address(UiText::data(e.web_address)).into(),
        )),
        _ => {}
    }
    let turn = if on {
        pm::experimental_turn_off()
    } else {
        pm::experimental_turn_on()
    };
    b.push(Block::Actions(vec![
        Action::new(format!("turn:{}", e.key), String::from(turn)),
        Action::new(format!("reset:{}", e.key), String::from(common::reset()))
            .off(on == default && given.is_none()),
    ]));
}

/// The screen on `store`'s settings; `leave`: what Back does (the web's
/// history, desktop's stack); `cache`: the shell's cache folder, for the
/// cache size's entry (desktop's). Opening it marks it seen: Options
/// lists it from now (`crate::state::experimental::in_options`).
pub fn screen(
    env: &Env,
    store: Store,
    leave: Rc<dyn Fn(&mut Cx)>,
    cache: Option<Rc<dyn CacheHost>>,
    log: Option<Rc<dyn LogHost>>,
) -> FedPage<Model> {
    let platform = env.platform;
    let settings = store(&mut |s| s.experimental_seen = true);
    if let Some(c) = &cache {
        c.measure();
    }
    let feed = PageFeed::default();
    let said: Rc<RefCell<Said>> = Rc::default();
    let model = Model {
        store: store.clone(),
        cache: cache.clone(),
        log: log.clone(),
        platform,
        said: said.clone(),
    };
    // A press made: kept, and the page as it is after it.
    let made: Made = {
        let (store, said, cache, log) = (store.clone(), said.clone(), cache.clone(), log.clone());
        Rc::new(move |p, cx| {
            if *p == Press::ClearCache
                && let Some(c) = &cache
            {
                c.clear();
            }
            said.borrow_mut().forget_copy();
            let notice = match (p, &log) {
                (Press::Forget, _) => Some(Notice::Forgotten),
                (Press::Act(a), Some(l)) => match l.act(a.id) {
                    // A copy put on the clipboard in the press itself, and
                    // said once the shell answers ([`Said::heard`]).
                    Some(text) => {
                        cx.request(said.borrow_mut().copy(a, text));
                        None
                    }
                    None => Some(Notice::Done(a)),
                },
                _ => None,
            };
            let after = store(&mut |s| apply(p, s));
            if let Some(l) = &log {
                l.follow(&after);
            }
            said.borrow_mut().say(notice);
            // Options under the screen (desktop's stack) shows the change
            // on the way back (`options_shell::experimental_store`).
            cx.broadcast(Message::new(super::options::OPTIONS_CHANGED));
            let view = cache.as_ref().map(|c| c.view());
            let log_view = log.as_ref().map(|l| l.view());
            doc_with(&after, platform, notice, view.as_ref(), log_view.as_ref())
        })
    };
    let shell: PageShell = {
        let (env, feed) = (env.clone(), feed.clone());
        Rc::new(move |call, cx| match call {
            PageCall::Leave => {
                leave(cx);
                None
            }
            PageCall::Button(id) => {
                let p = press(&id, &current(&store))?;
                if matches!(p, Press::ResetAll | Press::Forget) {
                    confirm(&env, &feed, made.clone(), p, cx);
                    return None;
                }
                Some(made(&p, cx))
            }
            PageCall::Field { .. } => None,
        })
    };
    let view = cache.as_ref().map(|c| c.view());
    let log_view = log.as_ref().map(|l| l.view());
    let page = PageScreen::new(
        env.clone(),
        NAME,
        doc_with(&settings, platform, None, view.as_ref(), log_view.as_ref()),
    )
    .with_shell(shell, feed.clone());
    FedPage::fed(page, feed, model).yielding()
}

/// The page fed again as the cache folder is measured or cleared.
pub struct Model {
    store: Store,
    cache: Option<Rc<dyn CacheHost>>,
    log: Option<Rc<dyn LogHost>>,
    platform: Platform,
    said: Rc<RefCell<Said>>,
}

/// What the page says of the last press, and the copy whose answer it
/// waits for.
#[derive(Default)]
struct Said {
    notice: Option<Notice>,
    /// Times it was said anew, a press's or an answer's (a press shows its
    /// page at once; counted so that the page fed later is not an older
    /// one).
    edits: u64,
    copying: Copying,
    /// The action whose text is being copied.
    copied: Option<&'static exp::Action>,
}

impl Said {
    fn say(&mut self, notice: Option<Notice>) {
        self.notice = notice;
        self.edits += 1;
    }

    /// The copy waited for is waited for no more: its late answer would
    /// replace what a press made since says.
    fn forget_copy(&mut self) {
        self.copying = Copying::default();
        self.copied = None;
    }

    /// The request that copies `text`, `action`'s.
    fn copy(&mut self, action: &'static exp::Action, text: String) -> UiRequest {
        self.copied = Some(action);
        self.copying.ask(text)
    }

    /// The shell's word on the copy waited for, if `message` is it: said.
    fn heard(&mut self, message: &Message) {
        if let Some(copied) = self.copying.answered(message)
            && let Some(action) = self.copied.take()
        {
            self.say(Some(if copied {
                Notice::Done(action)
            } else {
                Notice::CopyRefused(action)
            }));
        }
    }
}

impl PageModel for Model {
    fn version(&self) -> u64 {
        let cache = self.cache.as_ref().map_or(0, |c| c.version());
        cache
            .wrapping_mul(1 << 20)
            .wrapping_add(self.said.borrow().edits)
    }

    fn doc(&self) -> PageDoc {
        let view = self.cache.as_ref().map(|c| c.view());
        let log = self.log.as_ref().map(|l| l.view());
        doc_with(
            &current(&self.store),
            self.platform,
            self.said.borrow().notice,
            view.as_ref(),
            log.as_ref(),
        )
    }

    fn tick(&mut self, _cx: &mut Cx) {}

    fn message(&mut self, message: &Message, _cx: &mut Cx) {
        self.said.borrow_mut().heard(message);
    }
}

/// A press made: kept, and the page as it is after it.
type Made = Rc<dyn Fn(&Press, &mut Cx) -> PageDoc>;

/// Asks once before `p` (Reset all, Forget this screen), Cancel chosen
/// first, as the game's other resets do; once made, the page in `feed`.
fn confirm(
    env: &Env,
    feed: &PageFeed,
    made: Made,
    p: Press,
    cx: &mut Cx,
) {
    let (title, body, yes) = confirm_texts(&p);
    let feed = feed.clone();
    cx.overlay(
        ConfirmDialog::new(
            env.clone(),
            &title,
            &body,
            &yes,
            Rc::new(move |cx| {
                *feed.borrow_mut() = Some(made(&p, cx));
                cx.broadcast(Message::new(PAGE_CHANGED));
            }),
        ),
        true,
    );
}

/// The question before `p`: its title, text and button.
pub fn confirm_texts(p: &Press) -> (String, String, String) {
    match p {
        Press::Forget => (
            pm::experimental_forget_title().into(),
            pm::experimental_forget_body().into(),
            pm::experimental_forget().into(),
        ),
        _ => (
            pm::experimental_reset_all_title().into(),
            pm::experimental_reset_all_body().into(),
            common::reset().into(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screens::SharedTheme;
    use crate::state::settings;
    use crate::testing::Harness;
    use crate::{PointerKind, TextMode};
    use ddi_platform::storage::{self, MemoryStore};

    fn texts(doc: &PageDoc) -> Vec<String> {
        doc.blocks
            .iter()
            .flat_map(|b| match b {
                Block::Heading(t)
                | Block::Subheading(t)
                | Block::Text(t)
                | Block::Muted(t)
                | Block::Note(t)
                | Block::Mono(t) => vec![t.clone()],
                Block::Actions(a) => a.iter().map(|a| a.label.clone()).collect(),
                _ => vec![],
            })
            .collect()
    }

    fn buttons(doc: &PageDoc) -> Vec<(String, bool)> {
        doc.blocks
            .iter()
            .flat_map(|b| match b {
                Block::Actions(a) => a.iter().map(|a| (a.id.clone(), a.off)).collect(),
                _ => vec![],
            })
            .collect()
    }

    /// The page lists every entry with its key, what it does, its value
    /// against its default and its buttons; the warning first.
    #[test]
    fn the_page_lists_each_switch_with_its_value_and_default() {
        settings::forget_all_given();
        let s = Settings::default();
        for platform in [Platform::Web, Platform::Desktop] {
            let d = doc(&s, platform, None, None);
            assert_eq!(d.blocks[0], Block::Note(pm::experimental_warning().into()));
            let t = texts(&d);
            for e in exp::ENTRIES {
                assert_eq!(t.contains(&e.key.to_string()), e.on(platform), "{}", e.key);
                assert_eq!(t.contains(&e.line.to_string()), e.on(platform), "{}", e.key);
            }
            let switches = || {
                exp::entries(platform).filter(|e| matches!(e.kind, Kind::Switch { .. }))
            };
            let off: String = pm::experimental_off_default().into();
            let on: String = pm::experimental_on_default().into();
            let by_default = |on: bool| {
                switches()
                    .filter(|e| e.default() == Value::Switch(on))
                    .count()
            };
            assert_eq!(t.iter().filter(|x| **x == off).count(), by_default(false));
            assert_eq!(t.iter().filter(|x| **x == on).count(), by_default(true));
            // Each entry's Reset off at its default, Reset all too.
            let b = buttons(&d);
            for e in switches() {
                assert!(b.contains(&(format!("turn:{}", e.key), false)));
            }
            for e in exp::entries(platform) {
                assert!(b.contains(&(format!("reset:{}", e.key), true)));
            }
            assert!(b.contains(&("reset-all".into(), true)));
            let share = exp::ENTRIES.iter().find(|e| e.key == "share.uploader").unwrap();
            let flag: String = pm::experimental_flag(UiText::data(share.desktop_flag)).into();
            assert_eq!(t.contains(&flag), platform == Platform::Desktop);
        }
    }

    /// A shell that keeps the actions pressed through to it, `log.copy`
    /// giving "the lines".
    struct Host(RefCell<Vec<String>>);
    impl LogHost for Host {
        fn view(&self) -> LogView {
            LogView {
                given: Some("DDI_LOG=debug".into()),
                file: Some("cache:logs/ddi-1.001.log".into()),
            }
        }
        fn follow(&self, _: &Settings) {}
        fn act(&self, id: &str) -> Option<String> {
            self.0.borrow_mut().push(id.into());
            (id == "log.copy").then(|| "the lines".into())
        }
    }

    /// The web's page over `host`, open, in a window tall enough for all
    /// of it, and what it publishes.
    fn opened(host: Rc<Host>) -> (Harness, SharedTheme) {
        storage::install(Rc::new(MemoryStore::default()));
        settings::forget_all_given();
        let mut env = super::super::test_kit::env();
        env.platform = Platform::Web;
        let state = env.state.clone();
        let mut h = Harness::new(
            super::super::DESIGN,
            [1280.0, 9000.0],
            1.0,
            TextMode::Mirror,
        );
        h.push(screen(&env, stored(), Rc::new(|_| {}), None, Some(host)));
        h.run(0.3);
        (h, state)
    }

    /// The page's button `id` pressed, moved to by the arrows.
    fn press_button(h: &mut Harness, state: &SharedTheme, id: &str) {
        let items = state.borrow().page_items.clone();
        let item = format!("button:{id}");
        let at = items
            .iter()
            .position(|i| *i == item)
            .expect("a button of the page");
        let mut moves = 0;
        while state.borrow().page_focus != at as i32 {
            let down = state.borrow().page_focus < at as i32;
            let key = if down { "ArrowDown" } else { "ArrowUp" };
            h.key(key, key);
            moves += 1;
            assert!(moves <= items.len() + 1);
        }
        h.key("Enter", "Enter");
        h.run(0.3);
    }

    /// Whether the page says the last lines were copied, and whether that
    /// the clipboard refused them: whole, over as many lines as it takes.
    fn copy_said(h: &Harness) -> (bool, bool) {
        let shown = h.texts().join(" ");
        let done = exp::action("log.copy").unwrap().done;
        let refused = String::from(common::copy_refused());
        (shown.contains(done), shown.contains(&refused))
    }

    /// The logging's entries: the level's five choices and its Reset, the
    /// run's own switch and the file written shown from the shell, each
    /// platform's action pressed through to the shell (a copy put on the
    /// clipboard, said to be there or refused on the shell's word alone),
    /// and the level kept.
    #[test]
    fn the_logging_s_entries() {
        settings::forget_all_given();
        let s = Settings::default();
        let host = Host(Default::default());
        let view = host.view();
        let d = doc_with(&s, Platform::Desktop, None, None, Some(&view));
        let t = texts(&d);
        assert!(t.contains(&"DDI_LOG=debug".to_string()));
        assert!(t.contains(&"cache:logs/ddi-1.001.log".to_string()));
        let b = buttons(&d);
        for l in LogLevel::ALL {
            assert!(b.contains(&(format!("level:log.level:{}", l.name()), false)));
        }
        assert!(b.contains(&("act:log.open_folder".into(), false)));
        assert!(!b.iter().any(|(id, _)| id == "act:log.copy"), "the web's alone");
        let web = buttons(&doc_with(&s, Platform::Web, None, None, Some(&view)));
        assert!(web.contains(&("act:log.copy".into(), false)));
        assert!(!web.iter().any(|(id, _)| id == "act:log.open_folder"));
        assert!(!web.iter().any(|(id, _)| id == "turn:log.file"), "no file on the web");
        // A level pressed is kept, its Reset on.
        let p = press("level:log.level:debug", &s).unwrap();
        assert_eq!(p, Press::Level("log.level".into(), LogLevel::Debug));
        let mut after = s.clone();
        apply(&p, &mut after);
        assert_eq!(after.log_level, LogLevel::Debug);
        assert!(
            buttons(&doc_with(&after, Platform::Desktop, None, None, None))
                .contains(&("reset:log.level".into(), false))
        );
        assert_eq!(press("level:log.level:loud", &s), None);
        assert_eq!(press("act:nothing", &s), None);
        // Through the screen: the copy asked in the press, and the line
        // that says what became of it once the shell answers.
        let host = Rc::new(host);
        let (mut h, state) = opened(host.clone());
        press_button(&mut h, &state, "act:log.copy");
        let copies = |h: &Harness| -> Vec<Option<u32>> {
            h.requests
                .iter()
                .filter_map(|r| match r {
                    UiRequest::CopyText(t, n) if t == "the lines" => Some(*n),
                    _ => None,
                })
                .collect()
        };
        let first = copies(&h);
        assert!(matches!(first[..], [Some(_)]), "{first:?}");
        assert_eq!(*host.0.borrow(), ["log.copy"]);
        assert_eq!(copy_said(&h), (false, false), "not answered yet");
        h.answer_copy(false);
        h.run(0.3);
        assert_eq!(copy_said(&h), (false, true));
        // Again: the refusal goes with the press, and an answer to the
        // press before, or to a request without a number, is passed over.
        h.key("Enter", "Enter");
        h.run(0.3);
        assert_eq!(copies(&h).len(), 2);
        assert_eq!(copy_said(&h), (false, false));
        for other in [first[0], None] {
            h.ui.broadcast(crate::request::copy_answer(true, other));
            h.run(0.3);
            assert_eq!(copy_said(&h), (false, false), "{other:?}");
        }
        h.answer_copy(true);
        h.run(0.3);
        assert_eq!(copy_said(&h), (true, false));
    }

    /// A press made while the clipboard's answer is waited for (a browser
    /// asking the player first): the answer, when it comes, says nothing
    /// over what that press said, or over nothing where it said nothing.
    #[test]
    fn a_copy_s_late_answer_says_nothing_over_a_later_press() {
        let forgotten = String::from(pm::experimental_forgotten());
        for copied in [true, false] {
            let (mut h, state) = opened(Rc::new(Host(RefCell::default())));
            press_button(&mut h, &state, "act:log.copy");
            press_button(&mut h, &state, "forget");
            h.tap(PointerKind::Mouse, "Confirm");
            h.run(0.3);
            let says = |h: &Harness| h.texts().join(" ").contains(&forgotten);
            assert!(says(&h), "{:?}", h.texts());
            h.answer_copy(copied);
            h.run(0.3);
            assert!(says(&h), "copied {copied}: {:?}", h.texts());
            assert_eq!(copy_said(&h), (false, false), "copied {copied}");
            // The level chosen, which says nothing.
            press_button(&mut h, &state, "act:log.copy");
            press_button(&mut h, &state, "level:log.level:debug");
            h.answer_copy(copied);
            h.run(0.3);
            assert_eq!(copy_said(&h), (false, false), "copied {copied}");
        }
    }

    /// The stored settings' store reads them without writing them (a
    /// read leaves the stored text as it was, a field of another version
    /// kept), and keeps an edit as before.
    #[test]
    fn the_stored_settings_are_read_without_a_write() {
        use crate::state::settings::KEY;
        use ddi_platform::storage::Area;
        storage::install(Rc::new(MemoryStore::default()));
        settings::forget_all_given();
        let kept = Settings {
            speed: 3.0,
            level_decided: true,
            ..Settings::default()
        };
        kept.save();
        // As it loads (sanitized, and stored so).
        let kept = Settings::load();
        let text = storage::get(Area::Local, KEY)
            .unwrap()
            .replacen('{', r#"{"from_another_version":1,"#, 1);
        storage::set(Area::Local, KEY, &text).unwrap();
        let store = stored();
        assert_eq!(current(&store), kept);
        assert_eq!(Settings::load(), kept, "read as stored");
        assert_eq!(storage::get(Area::Local, KEY).as_deref(), Some(text.as_str()), "not written");
        store(&mut |s| apply(&Press::Turn("rooms.watch_link".into(), true), s));
        assert!(Settings::load().multiplayer_watch_link, "an edit kept");
    }

    /// Turned on, a switch is kept, says it differs from its default, and
    /// its Reset and Reset all come on; Reset puts it back.
    #[test]
    fn a_switch_turned_on_is_kept_marked_and_reset() {
        storage::install(Rc::new(MemoryStore::default()));
        settings::forget_all_given();
        let store = stored();
        let p = press("turn:rooms.rules_first", &current(&store)).unwrap();
        assert_eq!(p, Press::Turn("rooms.rules_first".into(), true));
        store(&mut |s| apply(&p, s));
        let s = Settings::load();
        assert!(s.multiplayer_rules_first && s.rules_first());
        let d = doc(&s, Platform::Web, None, None);
        let changed: String = pm::experimental_on_changed().into();
        assert!(texts(&d).contains(&changed));
        let b = buttons(&d);
        assert!(b.contains(&("reset:rooms.rules_first".into(), false)));
        assert!(b.contains(&("reset-all".into(), false)));
        let p = press("reset:rooms.rules_first", &s).unwrap();
        store(&mut |s| apply(&p, s));
        assert!(!Settings::load().multiplayer_rules_first);
    }

    /// Round E5b: the announcer's remarks, a choice of three, its
    /// default's label said as by default, each option a button (the one
    /// chosen primary), a press kept and marked as changed in gold, Reset
    /// back to today's; an option the entry does not have is no press.
    #[test]
    fn a_choice_is_chosen_kept_marked_and_reset() {
        // An option's label, as the table writes it (data).
        let label = |id: &str| -> UiText {
            let e = exp::ENTRIES.iter().find(|e| e.key == "announcer.remarks").unwrap();
            let exp::Kind::Choice { options, .. } = e.kind else {
                panic!("a choice")
            };
            UiText::data(options.iter().find(|(o, _)| *o == id).unwrap().1)
        };
        storage::install(Rc::new(MemoryStore::default()));
        settings::forget_all_given();
        let store = stored();
        for platform in [Platform::Web, Platform::Desktop] {
            let d = doc(&current(&store), platform, None, None);
            let t = texts(&d);
            let by_default: String = pm::experimental_size_default(label("fixed")).into();
            assert!(t.contains(&by_default), "{t:?}");
            let b = buttons(&d);
            for id in ["fixed", "hybrid", "by_part"] {
                assert!(b.contains(&(format!("choice:announcer.remarks:{id}"), false)));
            }
            assert!(b.contains(&("reset:announcer.remarks".into(), true)));
        }
        assert_eq!(press("choice:announcer.remarks:later", &current(&store)), None);
        assert_eq!(press("choice:log.level:hybrid", &current(&store)), None);
        let p = press("choice:announcer.remarks:hybrid", &current(&store)).unwrap();
        assert_eq!(p, Press::Choice("announcer.remarks".into(), "hybrid"));
        store(&mut |s| apply(&p, s));
        let s = Settings::load();
        assert_eq!(s.announcer_remarks, settings::AnnouncerRemarks::Hybrid);
        let d = doc(&s, Platform::Web, None, None);
        let changed: String = pm::experimental_size_changed(label("hybrid"), label("fixed")).into();
        assert!(texts(&d).contains(&changed));
        assert!(d.blocks.iter().any(|b| matches!(b, Block::Note(t) if *t == changed)));
        let primary = d.blocks.iter().any(|b| match b {
            Block::Actions(a) => a
                .iter()
                .any(|a| a.id == "choice:announcer.remarks:hybrid" && a.primary),
            _ => false,
        });
        assert!(primary);
        assert!(buttons(&d).contains(&("reset:announcer.remarks".into(), false)));
        assert_eq!(exp::changed_count(&s, Platform::Desktop), 1);
        let p = press("reset:announcer.remarks", &s).unwrap();
        store(&mut |s| apply(&p, s));
        let s = Settings::load();
        assert!(s.announcer_remarks.is_fixed());
        assert_eq!(exp::changed_count(&s, Platform::Desktop), 0);
    }

    /// A value the page's address gave is shown as the page's alone, the
    /// kept one beside it; turning the switch is the player's own, kept.
    #[test]
    fn an_address_value_is_shown_as_the_page_s_alone() {
        storage::install(Rc::new(MemoryStore::default()));
        settings::forget_all_given();
        settings::give_sharing(Some(true));
        let store = stored();
        let d = doc(&current(&store), Platform::Web, None, None);
        let given: String = pm::experimental_given_on().into();
        assert!(texts(&d).contains(&given));
        assert!(buttons(&d).contains(&("reset:share.uploader".into(), false)));
        // Turn off: the address's let go, Off kept.
        let p = press("turn:share.uploader", &current(&store)).unwrap();
        assert_eq!(p, Press::Turn("share.uploader".into(), false));
        store(&mut |s| apply(&p, s));
        let s = Settings::load();
        assert!(!s.sharing_on());
        assert!(!texts(&doc(&s, Platform::Web, None, None)).contains(&given));
    }

    /// Opening the screen marks it seen; Forget this screen sets
    /// everything back and clears the mark.
    #[test]
    fn forget_sets_everything_back_and_takes_it_out_of_options() {
        storage::install(Rc::new(MemoryStore::default()));
        settings::forget_all_given();
        let store = stored();
        store(&mut |s| s.experimental_seen = true);
        store(&mut |s| apply(&Press::Turn("rooms.watch_link".into(), true), s));
        assert!(exp::in_options(&Settings::load(), Platform::Desktop));
        store(&mut |s| apply(&Press::Forget, s));
        let s = Settings::load();
        assert!(!s.multiplayer_watch_link && !s.experimental_seen);
        assert!(!exp::in_options(&s, Platform::Desktop));
    }

    /// The screen by keys: a switch turned on by Enter is kept; Reset all
    /// asks first, Cancel focused, then resets; Back leaves.
    #[test]
    fn the_screen_turns_a_switch_and_asks_before_reset_all() {
        use crate::TextMode;
        use crate::testing::Harness;
        storage::install(Rc::new(MemoryStore::default()));
        settings::forget_all_given();
        let env = super::super::test_kit::env();
        let state = env.state.clone();
        let left: Rc<std::cell::Cell<bool>> = Rc::default();
        let l = left.clone();
        let mut h = Harness::new(super::super::DESIGN, [1280.0, 720.0], 1.0, TextMode::Mirror);
        h.push(screen(&env, stored(), Rc::new(move |_| l.set(true)), None, None));
        h.run(0.3);
        assert_eq!(state.borrow().screen, NAME);
        assert!(Settings::load().experimental_seen, "marked seen");
        let go_to = |h: &mut Harness, item: &str| {
            let items = state.borrow().page_items.clone();
            let at = items.iter().position(|i| i == item).unwrap_or_else(|| panic!("{items:?}"));
            let mut moves = 0;
            while state.borrow().page_focus != at as i32 {
                h.key("ArrowDown", "ArrowDown");
                moves += 1;
                assert!(moves <= items.len() + 1, "{item}");
            }
        };
        go_to(&mut h, "button:turn:rooms.watch_link");
        h.key("Enter", "Enter");
        h.run(0.1);
        assert!(Settings::load().multiplayer_watch_link);
        go_to(&mut h, "button:reset-all");
        h.key("Enter", "Enter");
        h.run(0.3);
        assert_eq!(h.ui.focused(), Some("Cancel"), "Cancel first");
        // Cancel: nothing changes.
        h.key("Enter", "Enter");
        h.run(0.3);
        assert!(Settings::load().multiplayer_watch_link);
        go_to(&mut h, "button:reset-all");
        h.key("Enter", "Enter");
        h.run(0.3);
        h.key("ArrowRight", "ArrowRight");
        assert_eq!(h.ui.focused(), Some("Confirm"));
        h.key("Enter", "Enter");
        h.run(0.3);
        assert!(!Settings::load().multiplayer_watch_link);
        assert!(Settings::load().experimental_seen, "Reset all keeps the screen listed");
        h.key("Escape", "Escape");
        h.run(0.3);
        assert!(left.get());
    }

    /// A shell's cache folder, faked: its view as set, its asks counted.
    #[derive(Default)]
    struct FakeCache {
        view: std::cell::Cell<CacheView>,
        version: std::cell::Cell<u64>,
        measured: std::cell::Cell<u32>,
        cleared: std::cell::Cell<u32>,
    }

    impl CacheHost for FakeCache {
        fn view(&self) -> CacheView {
            self.view.get()
        }
        fn version(&self) -> u64 {
            self.version.get()
        }
        fn measure(&self) {
            self.measured.set(self.measured.get() + 1);
        }
        fn clear(&self) {
            self.cleared.set(self.cleared.get() + 1);
        }
    }

    /// Desktop's cache size: its choices with the one chosen marked, what
    /// the folder holds once measured, Clear now asking the shell; a
    /// choice is kept and Reset puts it back.
    #[test]
    fn the_cache_size_shows_its_use_and_clears() {
        storage::install(Rc::new(MemoryStore::default()));
        settings::forget_all_given();
        let s = Settings::default();
        // The web has no such entry.
        assert!(!texts(&doc(&s, Platform::Web, None, None)).contains(&"cache.cap".to_string()));
        let measuring = CacheView::default();
        let d = doc(&s, Platform::Desktop, None, Some(&measuring));
        let t = texts(&d);
        let line: String = pm::experimental_cache_measuring().into();
        assert!(t.contains(&line));
        let default: String = pm::experimental_size_default(UiText::data(gigabytes(4))).into();
        assert!(t.contains(&default));
        let chosen: Vec<String> = d
            .blocks
            .iter()
            .flat_map(|b| match b {
                Block::Actions(a) => a
                    .iter()
                    .filter(|a| a.primary && a.id.starts_with("size:"))
                    .map(|a| a.id.clone())
                    .collect(),
                _ => vec![],
            })
            .collect();
        assert_eq!(chosen, ["size:cache.cap:4"]);
        let b = buttons(&d);
        assert!(b.contains(&("reset:cache.cap".into(), true)));
        assert!(b.contains(&("clear-cache".into(), false)));
        // Without the shell's cache, no Clear now.
        assert!(!buttons(&doc(&s, Platform::Desktop, None, None)).contains(&("clear-cache".into(), false)));
        // Measured, then cleared.
        let measured = CacheView {
            measured: Some((1_500_000_000, 200_000_000)),
            clearing: false,
            cleared: Some(900_000_000),
        };
        let t = texts(&doc(&s, Platform::Desktop, None, Some(&measured)));
        let used: String = pm::experimental_cache_used(
            super::super::data::size_text(1.5e9),
            super::super::data::size_text(2e8),
        )
        .into();
        assert!(t.contains(&used), "{t:?}");
        let cleared: String =
            pm::experimental_cache_cleared(super::super::data::size_text(9e8)).into();
        assert!(t.contains(&cleared));
        // A choice pressed: kept, marked changed; one not offered refused.
        assert_eq!(press("size:cache.cap:16", &s), Some(Press::Size("cache.cap".into(), 16)));
        assert_eq!(press("size:cache.cap:3", &s), None);
        assert_eq!(press("size:rooms.rules_first:4", &s), None);
        assert_eq!(press("turn:cache.cap", &s), None);
        let store = stored();
        store(&mut |s| apply(&Press::Size("cache.cap".into(), 16), s));
        let s = Settings::load();
        assert_eq!(s.cache_cap_bytes(), 16_000_000_000);
        let changed: String = pm::experimental_size_changed(
            UiText::data(gigabytes(16)),
            UiText::data(gigabytes(4)),
        )
        .into();
        assert!(texts(&doc(&s, Platform::Desktop, None, None)).contains(&changed));
        assert_eq!(exp::changed_count(&s, Platform::Desktop), 1);
        store(&mut |s| apply(&press("reset:cache.cap", s).unwrap(), s));
        assert_eq!(Settings::load().cache_cap_gb, settings::DEFAULT_CACHE_CAP_GB);
    }

    /// The screen over a shell's cache: measured as it opens, Clear now
    /// asks the shell, and the page follows the shell's view as it moves.
    #[test]
    fn the_screen_measures_clears_and_follows_the_cache() {
        use crate::TextMode;
        use crate::testing::Harness;
        storage::install(Rc::new(MemoryStore::default()));
        settings::forget_all_given();
        let mut env = super::super::test_kit::env();
        env.platform = Platform::Desktop;
        let state = env.state.clone();
        let cache = Rc::new(FakeCache::default());
        let mut h = Harness::new(super::super::DESIGN, [1280.0, 720.0], 1.0, TextMode::Mirror);
        h.push(screen(&env, stored(), Rc::new(|_| {}), Some(cache.clone()), None));
        h.run(0.3);
        assert_eq!(cache.measured.get(), 1);
        let items = state.borrow().page_items.clone();
        let at = items.iter().position(|i| i == "button:clear-cache").expect("Clear now");
        let mut moves = 0;
        while state.borrow().page_focus != at as i32 {
            h.key("ArrowDown", "ArrowDown");
            moves += 1;
            assert!(moves <= items.len() + 1);
        }
        h.key("Enter", "Enter");
        h.run(0.1);
        assert_eq!(cache.cleared.get(), 1, "Clear now asks once, at once");
        // The shell's view moves: the page shows it.
        cache.view.set(CacheView {
            measured: Some((3_000_000_000, 0)),
            ..CacheView::default()
        });
        cache.version.set(1);
        h.run(0.3);
        let used: String = pm::experimental_cache_used(
            super::super::data::size_text(3e9),
            super::super::data::size_text(0.0),
        )
        .into();
        assert!(h.texts().contains(&used), "{:?}", h.texts());
    }
}
