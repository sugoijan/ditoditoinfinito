//! The experimental settings (plan `ui-levels`, section 5 and
//! stage 4): switches for developing and testing the game and those kept
//! for a few people, listed by their own screen
//! (`crate::screens::experimental`, `#/experimental`, `--screen
//! experimental`) rather than in Options. Each entry is written in
//! `experimental.toml` (made a table at build time, [`ENTRIES`]) and bound
//! here to the setting it is ([`switch`]): the settings keep their keys,
//! values and effects, and the flags and addresses that set them keep
//! working (an address's value for the page alone, never stored:
//! [`given`]).
//!
//! Nothing here acts where a player cannot find it: an entry changed from
//! its default counts among Interface's changes at Basic
//! ([`changed_count`]), and Options lists the screen under Interface's
//! Troubleshooting once it was opened or anything on it is changed
//! ([`in_options`]).

use crate::screens::data::Platform;
use crate::state::settings::{self, AnnouncerRemarks, LogLevel, Settings};

/// An entry of `experimental.toml` (its comment says what each field is).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub key: &'static str,
    pub group: &'static str,
    pub name: &'static str,
    pub line: &'static str,
    pub kind: Kind,
    pub web: bool,
    pub desktop: bool,
    pub desktop_flag: &'static str,
    pub web_address: &'static str,
    pub play: bool,
    /// Buttons under it that do something (the shell carries them out).
    pub actions: &'static [Action],
}

/// A button of an entry's ([`Entry::actions`]): its id, its label and
/// the line once done (English data), and where it exists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Action {
    pub id: &'static str,
    pub label: &'static str,
    /// The line once it is done.
    pub done: &'static str,
    pub web: bool,
    pub desktop: bool,
}

impl Action {
    /// It exists on `platform`.
    pub fn on(&self, platform: Platform) -> bool {
        match platform {
            Platform::Web => self.web,
            Platform::Desktop => self.desktop,
        }
    }
}

/// What an entry holds, with its default.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// On or off.
    Switch { default: bool },
    /// A size in gigabytes, one of `choices` (rising).
    Gigabytes {
        default: u32,
        choices: &'static [u32],
    },
    /// A log level ([`LogLevel`]), by name.
    Level { default: &'static str },
    /// One of `options`, each its id (as stored) and its label (as shown),
    /// in the order shown; `default` an id (round E5b).
    Choice {
        default: &'static str,
        options: &'static [(&'static str, &'static str)],
    },
}

/// An entry's value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Value {
    Switch(bool),
    Gigabytes(u32),
    Level(LogLevel),
    /// A choice's option, by its id.
    Choice(&'static str),
}

include!(concat!(env!("OUT_DIR"), "/experimental.rs"));

impl Kind {
    /// A choice's option `id` (its id as the table writes it, and its
    /// label), if it is one of its options; none for any other kind.
    pub fn option(&self, id: &str) -> Option<(&'static str, &'static str)> {
        match self {
            Kind::Choice { options, .. } => options.iter().find(|(o, _)| *o == id).copied(),
            _ => None,
        }
    }
}

impl Entry {
    /// It exists on `platform`.
    pub fn on(&self, platform: Platform) -> bool {
        match platform {
            Platform::Web => self.web,
            Platform::Desktop => self.desktop,
        }
    }

    /// Its value in a fresh profile.
    pub fn default(&self) -> Value {
        match self.kind {
            Kind::Switch { default } => Value::Switch(default),
            Kind::Gigabytes { default, .. } => Value::Gigabytes(default),
            Kind::Level { default } => Value::Level(LogLevel::from_name(default).unwrap_or_default()),
            Kind::Choice { default, .. } => Value::Choice(default),
        }
    }
}

/// The entries on `platform`, in the file's order.
pub fn entries(platform: Platform) -> impl Iterator<Item = &'static Entry> {
    ENTRIES.iter().filter(move |e| e.on(platform))
}

/// Entry `key`, if there is one.
pub fn entry(key: &str) -> Option<&'static Entry> {
    ENTRIES.iter().find(|e| e.key == key)
}

/// The entries' action `id`, if there is one.
pub fn action(id: &str) -> Option<&'static Action> {
    ENTRIES.iter().flat_map(|e| e.actions).find(|a| a.id == id)
}

/// Which hidden setting a switch is (an address may give each for the
/// page: [`settings::given`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Switch {
    RulesFirst,
    WatchLink,
    Sharing,
    /// Desktop's log file ([`Settings::log_file_off`], stored inverted).
    LogFile,
    /// Desktop's log file as JSON lines ([`Settings::log_json`]).
    LogJson,
    /// Settings' pictures drawn ahead ([`Settings::stills_ahead_off`],
    /// stored inverted; round PL).
    StillsAhead,
    /// Presses corrected from the earlier plays
    /// ([`Settings::press_correction`]).
    PressCorrection,
    /// The check of a sound output the game asks for
    /// ([`Settings::sound_check`]).
    SoundCheck,
}

/// The setting switch `key` is bound to (`None`: no such switch in code,
/// which the tests refuse).
pub fn switch(key: &str) -> Option<Switch> {
    Some(match key {
        "rooms.rules_first" => Switch::RulesFirst,
        "rooms.watch_link" => Switch::WatchLink,
        "share.uploader" => Switch::Sharing,
        "log.file" => Switch::LogFile,
        "log.json" => Switch::LogJson,
        "stills.ahead" => Switch::StillsAhead,
        "presses.correct" => Switch::PressCorrection,
        "sound.check" => Switch::SoundCheck,
        _ => return None,
    })
}

impl Switch {
    /// Every switch an address may give for the page, in the order its
    /// values are kept.
    pub const ALL: [Switch; 3] = [Switch::RulesFirst, Switch::WatchLink, Switch::Sharing];

    /// As stored.
    pub fn stored(self, s: &Settings) -> bool {
        match self {
            Switch::RulesFirst => s.multiplayer_rules_first,
            Switch::WatchLink => s.multiplayer_watch_link,
            Switch::Sharing => s.sharing,
            Switch::LogFile => !s.log_file_off,
            Switch::LogJson => s.log_json,
            Switch::StillsAhead => !s.stills_ahead_off,
            Switch::PressCorrection => s.press_correction,
            Switch::SoundCheck => s.sound_check,
        }
    }

    /// What an address gave for the page, where it did
    /// ([`settings::given`]; [`Switch::ALL`] alone may be).
    pub fn given(self) -> Option<bool> {
        Switch::ALL
            .contains(&self)
            .then(|| settings::given(self))
            .flatten()
    }

    /// In effect: the address's for the page, else as stored.
    pub fn value(self, s: &Settings) -> bool {
        self.given().unwrap_or_else(|| self.stored(s))
    }

    /// Set by the player on the screen: stored, and the page follows it
    /// from now (an address's value for it let go).
    pub fn set(self, s: &mut Settings, on: bool) {
        match self {
            Switch::RulesFirst => s.multiplayer_rules_first = on,
            Switch::WatchLink => s.multiplayer_watch_link = on,
            Switch::Sharing => s.sharing = on,
            Switch::LogFile => s.log_file_off = !on,
            Switch::LogJson => s.log_json = on,
            Switch::StillsAhead => s.stills_ahead_off = !on,
            Switch::PressCorrection => s.press_correction = on,
            Switch::SoundCheck => s.sound_check = on,
        }
        if Switch::ALL.contains(&self) {
            settings::forget_given(self);
        }
    }
}

/// Which setting a size is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    /// Desktop's cache folder's cap ([`Settings::cache_cap_gb`]).
    CacheCap,
}

/// The setting size `key` is bound to (`None`: no such size in code).
pub fn size(key: &str) -> Option<Size> {
    Some(match key {
        "cache.cap" => Size::CacheCap,
        _ => return None,
    })
}

impl Size {
    /// As stored, in gigabytes.
    pub fn stored(self, s: &Settings) -> u32 {
        match self {
            Size::CacheCap => s.cache_cap_gb,
        }
    }

    pub fn set(self, s: &mut Settings, gb: u32) {
        match self {
            Size::CacheCap => s.cache_cap_gb = gb,
        }
    }
}

/// Which setting a level is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LevelSetting {
    /// The game's own log level ([`Settings::log_level`]).
    Log,
}

/// The setting level `key` is bound to (`None`: no such level in code).
pub fn level(key: &str) -> Option<LevelSetting> {
    Some(match key {
        "log.level" => LevelSetting::Log,
        _ => return None,
    })
}

impl LevelSetting {
    pub fn stored(self, s: &Settings) -> LogLevel {
        match self {
            LevelSetting::Log => s.log_level,
        }
    }

    pub fn set(self, s: &mut Settings, l: LogLevel) {
        match self {
            LevelSetting::Log => s.log_level = l,
        }
    }
}

/// Which setting a named choice is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChoiceSetting {
    /// What the announcer's remarks are read against
    /// ([`Settings::announcer_remarks`], round E5b).
    AnnouncerRemarks,
}

/// The setting choice `key` is bound to (`None`: no such choice in code).
pub fn choice(key: &str) -> Option<ChoiceSetting> {
    Some(match key {
        "announcer.remarks" => ChoiceSetting::AnnouncerRemarks,
        _ => return None,
    })
}

impl ChoiceSetting {
    /// As stored: its option's id.
    pub fn stored(self, s: &Settings) -> &'static str {
        match self {
            ChoiceSetting::AnnouncerRemarks => s.announcer_remarks.name(),
        }
    }

    /// Set to the option `id` (one it does not know does nothing).
    pub fn set(self, s: &mut Settings, id: &str) {
        match self {
            ChoiceSetting::AnnouncerRemarks => {
                if let Some(r) = AnnouncerRemarks::from_name(id) {
                    s.announcer_remarks = r;
                    // The player's level, worked out from now on or no more.
                    crate::state::expected::level::want(s);
                }
            }
        }
    }
}

/// Entry `e`'s value in effect.
pub fn value(s: &Settings, e: &Entry) -> Value {
    match e.kind {
        Kind::Switch { .. } => Value::Switch(switch(e.key).is_some_and(|w| w.value(s))),
        Kind::Gigabytes { .. } => Value::Gigabytes(size(e.key).map_or(0, |z| z.stored(s))),
        Kind::Level { .. } => Value::Level(level(e.key).map_or_else(LogLevel::default, |l| l.stored(s))),
        Kind::Choice { default, .. } => {
            let stored = choice(e.key).map_or(default, |c| c.stored(s));
            // The table's own id, so that the value is the table's.
            Value::Choice(e.kind.option(stored).map_or(default, |(id, _)| id))
        }
    }
}

/// Entry `e` differs from its default (in effect: an address's value
/// counts, it acts on the page).
pub fn changed(s: &Settings, e: &Entry) -> bool {
    value(s, e) != e.default()
}

/// How many of `platform`'s entries differ from their defaults.
pub fn changed_count(s: &Settings, platform: Platform) -> usize {
    entries(platform).filter(|e| changed(s, e)).count()
}

/// Entry `key` set to `value` (stored; the caller saves). A value of the
/// other kind does nothing.
pub fn set(s: &mut Settings, key: &str, value: Value) {
    match value {
        Value::Switch(on) => {
            if let Some(w) = switch(key) {
                w.set(s, on);
            }
        }
        Value::Gigabytes(gb) => {
            if let Some(z) = size(key) {
                z.set(s, gb);
            }
        }
        Value::Level(l) => {
            if let Some(z) = level(key) {
                z.set(s, l);
            }
        }
        Value::Choice(id) => {
            if let Some(c) = choice(key) {
                c.set(s, id);
            }
        }
    }
}

/// Entry `key` back to its default.
pub fn reset(s: &mut Settings, key: &str) {
    if let Some(e) = entry(key) {
        set(s, key, e.default());
    }
}

/// Every entry back to its default (on every platform: they are
/// settings).
pub fn reset_all(s: &mut Settings) {
    for e in ENTRIES {
        set(s, e.key, e.default());
    }
}

/// Options lists the screen (under Interface's Troubleshooting, at
/// Advanced): once it was opened on this device, or while anything on it
/// differs from its default.
pub fn in_options(s: &Settings, platform: Platform) -> bool {
    s.experimental_seen || changed_count(s, platform) > 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clear_given() {
        settings::forget_all_given();
    }

    /// Every entry of the file is bound to a setting, the keys are unique,
    /// each is somewhere and its default is the setting's own default.
    #[test]
    fn every_entry_is_a_setting_with_its_default() {
        clear_given();
        assert!(!ENTRIES.is_empty());
        let defaults = Settings::default();
        for e in ENTRIES {
            let other = match e.kind {
                Kind::Switch { default } => {
                    let w = switch(e.key).unwrap_or_else(|| panic!("{} bound in code", e.key));
                    assert_eq!(w.stored(&defaults), default, "{}", e.key);
                    Value::Switch(!default)
                }
                Kind::Gigabytes { default, choices } => {
                    let z = size(e.key).unwrap_or_else(|| panic!("{} bound in code", e.key));
                    assert_eq!(z.stored(&defaults), default, "{}", e.key);
                    Value::Gigabytes(*choices.iter().find(|c| **c != default).unwrap())
                }
                Kind::Level { default } => {
                    let z = level(e.key).unwrap_or_else(|| panic!("{} bound in code", e.key));
                    assert_eq!(z.stored(&defaults).name(), default, "{}", e.key);
                    Value::Level(LogLevel::Trace)
                }
                Kind::Choice { default, options } => {
                    let c = choice(e.key).unwrap_or_else(|| panic!("{} bound in code", e.key));
                    assert_eq!(c.stored(&defaults), default, "{}", e.key);
                    Value::Choice(options.iter().find(|(id, _)| *id != default).unwrap().0)
                }
            };
            assert_eq!(value(&defaults, e), e.default(), "{}", e.key);
            assert!(e.web || e.desktop, "{} is somewhere", e.key);
            assert!(!e.name.is_empty() && !e.line.is_empty(), "{}", e.key);
            // The one that changes a play.
            assert_eq!(e.play, e.key == "presses.correct", "{}", e.key);
            // Its own field, and no other.
            let mut s = Settings::default();
            set(&mut s, e.key, other);
            for platform in [Platform::Web, Platform::Desktop] {
                assert_eq!(
                    changed_count(&s, platform),
                    usize::from(e.on(platform)),
                    "{}",
                    e.key
                );
            }
            reset(&mut s, e.key);
            assert_eq!(s, Settings::default(), "{}", e.key);
        }
        let keys: std::collections::HashSet<_> = ENTRIES.iter().map(|e| e.key).collect();
        assert_eq!(keys.len(), ENTRIES.len());
    }

    /// The three hidden switches the settings had before the screen are
    /// on it, by the fields the flags set.
    #[test]
    fn the_hidden_switches_are_listed() {
        clear_given();
        let mut s = Settings::default();
        set(&mut s, "share.uploader", Value::Switch(true));
        set(&mut s, "rooms.rules_first", Value::Switch(true));
        set(&mut s, "rooms.watch_link", Value::Switch(true));
        assert!(s.sharing && s.multiplayer_rules_first && s.multiplayer_watch_link);
        assert!(s.sharing_on() && s.rules_first() && s.watch_link());
        reset_all(&mut s);
        assert_eq!(s, Settings::default());
    }

    /// The logging's two entries: the level on both platforms, the file
    /// desktop's alone and on by default (stored as its Off), each with
    /// its platform's action, and neither given by an address.
    #[test]
    fn the_log_level_and_file() {
        clear_given();
        let level = entry("log.level").unwrap();
        assert!(level.web && level.desktop);
        assert_eq!(level.default(), Value::Level(LogLevel::Info));
        let file = entry("log.file").unwrap();
        assert!(file.desktop && !file.web);
        assert_eq!(file.default(), Value::Switch(true));
        let actions = |p: Platform| -> Vec<&str> {
            entries(p)
                .flat_map(|e| e.actions.iter().filter(move |a| a.on(p)).map(|a| a.id))
                .collect()
        };
        assert_eq!(actions(Platform::Web), ["log.copy"]);
        assert_eq!(actions(Platform::Desktop), ["log.open_folder"]);
        let mut s = Settings::default();
        set(&mut s, "log.file", Value::Switch(false));
        assert!(s.log_file_off);
        assert_eq!(Switch::LogFile.given(), None);
        set(&mut s, "log.level", Value::Level(LogLevel::Debug));
        assert_eq!(s.log_level, LogLevel::Debug);
        assert_eq!(changed_count(&s, Platform::Desktop), 2);
        assert_eq!(changed_count(&s, Platform::Web), 1);
        let text = serde_json::to_string(&Settings::default()).unwrap();
        assert!(!text.contains("log_"), "neither stored at its default");
        reset_all(&mut s);
        assert_eq!(s, Settings::default());
    }

    /// An address's value is the page's: it shows and counts as in
    /// effect, is never stored, and gives way once the player sets the
    /// switch on the screen.
    #[test]
    fn an_address_value_counts_and_gives_way() {
        clear_given();
        let mut s = Settings::default();
        settings::give_hidden(Some(true), None);
        settings::give_sharing(Some(true));
        assert_eq!(Switch::RulesFirst.given(), Some(true));
        assert!(Switch::RulesFirst.value(&s) && !Switch::RulesFirst.stored(&s));
        assert_eq!(changed_count(&s, Platform::Web), 2);
        assert!(in_options(&s, Platform::Web));
        // Set off by the player: stored off, the address's let go.
        set(&mut s, "rooms.rules_first", Value::Switch(false));
        assert_eq!(Switch::RulesFirst.given(), None);
        assert!(!s.rules_first());
        assert_eq!(Switch::Sharing.given(), Some(true), "the others' kept");
        reset_all(&mut s);
        assert_eq!(Switch::ALL.map(settings::given), [None; 3]);
        assert_eq!(changed_count(&s, Platform::Web), 0);
        assert!(!in_options(&s, Platform::Web));
    }

    /// Options lists the screen once it was opened, or while anything
    /// differs.
    #[test]
    fn options_lists_it_once_seen_or_changed() {
        clear_given();
        let mut s = Settings::default();
        assert!(!in_options(&s, Platform::Desktop));
        s.multiplayer_watch_link = true;
        assert!(in_options(&s, Platform::Desktop));
        s.multiplayer_watch_link = false;
        s.experimental_seen = true;
        assert!(in_options(&s, Platform::Desktop));
    }

    /// The cache's cap is desktop's alone, stored only where it differs
    /// from its default, and never taken below its floor.
    #[test]
    fn the_cache_cap_is_desktop_s_with_a_floor() {
        let e = entry("cache.cap").unwrap();
        assert!(e.desktop && !e.web);
        let Kind::Gigabytes { default, choices } = e.kind else {
            panic!("a size");
        };
        assert_eq!(default, settings::DEFAULT_CACHE_CAP_GB);
        assert_eq!(
            choices[0],
            settings::CACHE_CAP_GB_MIN,
            "the least choice is the floor"
        );
        let text = serde_json::to_string(&Settings::default()).unwrap();
        assert!(!text.contains("cache_cap_gb"));
        let mut s = Settings::default();
        set(&mut s, "cache.cap", Value::Gigabytes(16));
        assert_eq!(s.cache_cap_bytes(), 16_000_000_000);
        let back: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back.cache_cap_gb, 16);
        assert_eq!(changed_count(&s, Platform::Desktop), 1);
        assert_eq!(changed_count(&s, Platform::Web), 0, "not the web's");
        s.cache_cap_gb = 0;
        assert_eq!(s.cache_cap_bytes(), 1_000_000_000, "the floor");
        reset_all(&mut s);
        assert_eq!(s, Settings::default());
    }

    /// Round E5b: the announcer's remarks, a choice of three on both
    /// platforms, each option the setting's own, stored only where it is
    /// not today's, and an unknown word read as today's.
    #[test]
    fn the_announcer_s_remarks_are_a_choice_of_three() {
        let e = entry("announcer.remarks").unwrap();
        assert!(e.web && e.desktop && !e.play);
        let Kind::Choice { default, options } = e.kind else {
            panic!("a choice");
        };
        assert_eq!(default, "fixed");
        let ids: Vec<&str> = options.iter().map(|(id, _)| *id).collect();
        assert_eq!(ids, AnnouncerRemarks::ALL.map(AnnouncerRemarks::name));
        let mut s = Settings::default();
        assert_eq!(value(&s, e), Value::Choice("fixed"));
        assert!(!serde_json::to_string(&s).unwrap().contains("announcer_remarks"));
        for r in AnnouncerRemarks::ALL {
            set(&mut s, e.key, Value::Choice(r.name()));
            assert_eq!(s.announcer_remarks, r);
            assert_eq!(value(&s, e), Value::Choice(r.name()));
            assert_eq!(changed_count(&s, Platform::Web), usize::from(!r.is_fixed()));
            let text = serde_json::to_string(&s).unwrap();
            assert_eq!(text.contains("\"announcer_remarks\""), !r.is_fixed(), "{text}");
            let back: Settings = serde_json::from_str(&text).unwrap();
            assert_eq!(back.announcer_remarks, r);
        }
        set(&mut s, e.key, Value::Choice("nonsense"));
        assert_eq!(s.announcer_remarks, AnnouncerRemarks::ByPart, "an unknown id does nothing");
        let odd: Settings = serde_json::from_str(r#"{"announcer_remarks": "later"}"#).unwrap();
        assert_eq!(odd.announcer_remarks, AnnouncerRemarks::Fixed);
        reset(&mut s, e.key);
        assert_eq!(s, Settings::default());
    }

    /// The seen mark is left out of the stored settings while off, so
    /// settings stored before it read and write the same.
    #[test]
    fn the_seen_mark_is_stored_only_when_set() {
        let off = serde_json::to_string(&Settings::default()).unwrap();
        assert!(!off.contains("experimental_seen"));
        let on = Settings {
            experimental_seen: true,
            ..Settings::default()
        };
        let text = serde_json::to_string(&on).unwrap();
        assert!(text.contains("\"experimental_seen\":true"));
        let back: Settings = serde_json::from_str(&text).unwrap();
        assert!(back.experimental_seen);
    }
}
