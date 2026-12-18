//! A pack's `when` (plan `announcer-revamp`, section 2.10; round S7a): a
//! take said only where the moment it is told for meets its conditions,
//! over a fixed vocabulary of what the game knows of the play at that
//! moment ([`Facts`]). Lua only leaves the conditions as plain data at
//! load (`ddi_library::announcer::script`); they are read here
//! ([`When::read`]) and met or not here, by Rust, when the moment is told
//! ([`When::holds`]). A take whose conditions are not met is not drawn;
//! a line left with none falls back along its chain.
//!
//! PROVISIONAL (proposed, round S7a, not the maintainer's): the words,
//! the life's bands and the rule that a condition on what a moment does
//! not know is not met.

use serde::{Deserialize, Serialize};

use crate::Form;

/// The largest number a condition takes.
pub const MOST: u32 = 1_000_000;

/// How full the life gauge is, as a condition reads it (proposed).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Life {
    /// In danger (the gauge's danger line, where the play can fail).
    Danger,
    /// Under half, not in danger.
    Low,
    /// Half or more, not full.
    High,
    /// Full.
    Full,
}

impl Life {
    pub const ALL: [Life; 4] = [Life::Danger, Life::Low, Life::High, Life::Full];

    /// Its word in a pack's script.
    pub fn word(self) -> &'static str {
        match self {
            Life::Danger => "danger",
            Life::Low => "low",
            Life::High => "high",
            Life::Full => "full",
        }
    }

    /// The band of a gauge at `life` (0 to 1), in `danger` or not.
    pub fn of(life: f64, danger: bool) -> Life {
        if life >= 1.0 {
            Life::Full
        } else if danger {
            Life::Danger
        } else if life >= 0.5 {
            Life::High
        } else {
            Life::Low
        }
    }
}

/// How much of a stretch the chart is for the player, as the player
/// model says (`ddi_ui::state::history::model::Stretch`, its known
/// values).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stretch {
    Comfortable,
    Fair,
    Stretch,
    OutOfReach,
}

impl Stretch {
    pub const ALL: [Stretch; 4] = [
        Stretch::Comfortable,
        Stretch::Fair,
        Stretch::Stretch,
        Stretch::OutOfReach,
    ];

    /// Its word in a pack's script.
    pub fn word(self) -> &'static str {
        match self {
            Stretch::Comfortable => "comfortable",
            Stretch::Fair => "fair",
            Stretch::Stretch => "stretch",
            Stretch::OutOfReach => "out_of_reach",
        }
    }
}

/// A form's word in a pack's script.
fn form_word(f: Form) -> &'static str {
    match f {
        Form::Rough => "rough",
        Form::Even => "even",
        Form::Strong => "strong",
        Form::OnFire => "on_fire",
    }
}

/// What a moment knows of the play when it is told, for a pack's `when`;
/// none of each where it does not know it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Facts {
    /// The combo: a milestone's count; for a combo broken, the combo it
    /// broke at; else the combo as the moment is raised.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub combo: Option<u32>,
    /// The combo a combo broken (and the retort answering it) broke at.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub broke_at: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub life: Option<Life>,
    /// The hidden evaluation's state, where it runs (DDI, a play of
    /// one's own) and has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub form: Option<Form>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stretch: Option<Stretch>,
    /// Counting plays of the chart of this kind before this one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plays: Option<u32>,
    /// The song is one of the player's favorites.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub favorite: Option<bool>,
}

impl Facts {
    /// Nothing known.
    pub fn is_empty(&self) -> bool {
        *self == Facts::default()
    }
}

/// From `at_least` to under `below`, each where given.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Range {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at_least: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub below: Option<u32>,
}

impl Range {
    fn is_any(&self) -> bool {
        self.at_least.is_none() && self.below.is_none()
    }

    /// Met by `n` (none: not known, so not met where it says anything).
    fn holds(&self, n: Option<u32>) -> bool {
        if self.is_any() {
            return true;
        }
        n.is_some_and(|n| self.at_least.is_none_or(|a| n >= a) && self.below.is_none_or(|b| n < b))
    }
}

/// A take's conditions: each one given must be met (none: always).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct When {
    #[serde(default, skip_serializing_if = "Range::is_any")]
    pub combo: Range,
    #[serde(default, skip_serializing_if = "Range::is_any")]
    pub broke_at: Range,
    /// One of these (none: any).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub life: Vec<Life>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub form: Vec<Form>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stretch: Vec<Stretch>,
    #[serde(default, skip_serializing_if = "Range::is_any")]
    pub plays: Range,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub favorite: Option<bool>,
}

/// A value a script gave a word of `when`, as its run left it.
#[derive(Clone, Debug, PartialEq)]
pub enum Given {
    Number(f64),
    Text(String),
    /// A list (of words).
    Texts(Vec<String>),
    Bool(bool),
    /// Anything else (a function, a table of tables).
    Other,
}

/// The vocabulary: each word and what it takes, in the order documented.
pub const WORDS: [&str; 10] = [
    "combo_at_least",
    "combo_below",
    "broke_at_least",
    "broke_below",
    "life",
    "form",
    "stretch",
    "plays_at_least",
    "plays_below",
    "favorite",
];

impl When {
    /// No condition: said whenever.
    pub fn is_always(&self) -> bool {
        *self == When::default()
    }

    /// Whether `facts` meet every condition (one on what they do not
    /// know is not met).
    pub fn holds(&self, facts: &Facts) -> bool {
        self.combo.holds(facts.combo)
            && self.broke_at.holds(facts.broke_at)
            && one_of(&self.life, facts.life)
            && one_of(&self.form, facts.form)
            && one_of(&self.stretch, facts.stretch)
            && self.plays.holds(facts.plays)
            && self.favorite.is_none_or(|f| facts.favorite == Some(f))
    }

    /// The conditions a script gave (`given`: each word and its value),
    /// checked: an unknown word or a value of the wrong type is an error
    /// naming the word, never left out.
    pub fn read(given: &[(String, Given)]) -> Result<When, String> {
        let mut w = When::default();
        let mut sorted: Vec<&(String, Given)> = given.iter().collect();
        sorted.sort_by(|a, b| a.0.cmp(&b.0));
        for (word, value) in sorted {
            let number = || match value {
                Given::Number(n) if n.fract() == 0.0 && (0.0..=f64::from(MOST)).contains(n) => {
                    Ok(*n as u32)
                }
                _ => Err(format!("when: {word} is a whole number from 0 to {MOST}")),
            };
            match word.as_str() {
                "combo_at_least" => w.combo.at_least = Some(number()?),
                "combo_below" => w.combo.below = Some(number()?),
                "broke_at_least" => w.broke_at.at_least = Some(number()?),
                "broke_below" => w.broke_at.below = Some(number()?),
                "plays_at_least" => w.plays.at_least = Some(number()?),
                "plays_below" => w.plays.below = Some(number()?),
                "life" => w.life = words(word, value, &Life::ALL, |l| l.word())?,
                "form" => w.form = words(word, value, &Form::ALL, |f| form_word(*f))?,
                "stretch" => w.stretch = words(word, value, &Stretch::ALL, |s| s.word())?,
                "favorite" => match value {
                    Given::Bool(b) => w.favorite = Some(*b),
                    _ => return Err(format!("when: {word} is true or false")),
                },
                _ => return Err(format!("when: \"{}\" is no condition", cut(word))),
            }
        }
        Ok(w)
    }

    /// Its conditions as a script writes them, in the vocabulary's order:
    /// each word and its value in Lua (the studio's export).
    pub fn lua_fields(&self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        let mut range = |at: &str, below: &str, r: &Range| {
            if let Some(n) = r.at_least {
                out.push((at.to_string(), n.to_string()));
            }
            if let Some(n) = r.below {
                out.push((below.to_string(), n.to_string()));
            }
        };
        range("combo_at_least", "combo_below", &self.combo);
        range("broke_at_least", "broke_below", &self.broke_at);
        let list = |names: Vec<&str>| -> String {
            match names.as_slice() {
                [one] => format!("\"{one}\""),
                _ => {
                    let quoted: Vec<String> = names.iter().map(|n| format!("\"{n}\"")).collect();
                    format!("{{ {} }}", quoted.join(", "))
                }
            }
        };
        let mut lists = Vec::new();
        if !self.life.is_empty() {
            lists.push(("life", list(self.life.iter().map(|l| l.word()).collect())));
        }
        if !self.form.is_empty() {
            lists.push((
                "form",
                list(self.form.iter().map(|f| form_word(*f)).collect()),
            ));
        }
        if !self.stretch.is_empty() {
            lists.push((
                "stretch",
                list(self.stretch.iter().map(|s| s.word()).collect()),
            ));
        }
        out.extend(lists.into_iter().map(|(k, v)| (k.to_string(), v)));
        let mut range = |at: &str, below: &str, r: &Range| {
            if let Some(n) = r.at_least {
                out.push((at.to_string(), n.to_string()));
            }
            if let Some(n) = r.below {
                out.push((below.to_string(), n.to_string()));
            }
        };
        range("plays_at_least", "plays_below", &self.plays);
        if let Some(f) = self.favorite {
            out.push(("favorite".to_string(), f.to_string()));
        }
        out
    }
}

/// Whether `v` is one of `list` (an empty list: any, known or not).
fn one_of<T: PartialEq>(list: &[T], v: Option<T>) -> bool {
    list.is_empty() || v.is_some_and(|v| list.contains(&v))
}

/// `value`, one of `all`'s words or a list of them, each once, in
/// `all`'s order.
fn words<T: Copy + PartialEq>(
    word: &str,
    value: &Given,
    all: &[T],
    name: impl Fn(&T) -> &'static str,
) -> Result<Vec<T>, String> {
    let names: Vec<&str> = all.iter().map(&name).collect();
    let wrong = || {
        format!(
            "when: {word} is one of {} (or a list of them)",
            names.join(", ")
        )
    };
    let given: Vec<&str> = match value {
        Given::Text(t) => vec![t.as_str()],
        Given::Texts(ts) if !ts.is_empty() => ts.iter().map(String::as_str).collect(),
        _ => return Err(wrong()),
    };
    let mut out = Vec::new();
    for g in given {
        let Some(v) = all.iter().find(|v| name(v) == g) else {
            return Err(wrong());
        };
        if !out.contains(v) {
            out.push(*v);
        }
    }
    out.sort_by_key(|v| all.iter().position(|a| a == v));
    Ok(out)
}

/// `s`, cut for a message.
fn cut(s: &str) -> String {
    s.chars().take(48).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn given(pairs: &[(&str, Given)]) -> Vec<(String, Given)> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect()
    }

    /// Each word read, met and not met; a fact not known meets nothing.
    #[test]
    fn each_word_is_read_and_met() {
        let w = When::read(&given(&[
            ("combo_at_least", Given::Number(200.0)),
            ("life", Given::Texts(vec!["high".into(), "full".into()])),
            ("favorite", Given::Bool(true)),
        ]))
        .unwrap();
        let mut f = Facts {
            combo: Some(250),
            life: Some(Life::Full),
            favorite: Some(true),
            ..Facts::default()
        };
        assert!(w.holds(&f));
        f.combo = Some(199);
        assert!(!w.holds(&f));
        f.combo = None;
        assert!(!w.holds(&f), "a condition on what is not known is not met");
        assert!(When::default().holds(&Facts::default()));
        let w = When::read(&given(&[
            ("plays_below", Given::Number(3.0)),
            ("stretch", Given::Text("out_of_reach".into())),
            ("form", Given::Text("on_fire".into())),
            ("broke_at_least", Given::Number(100.0)),
        ]))
        .unwrap();
        let f = Facts {
            plays: Some(2),
            stretch: Some(Stretch::OutOfReach),
            form: Some(Form::OnFire),
            broke_at: Some(100),
            ..Facts::default()
        };
        assert!(w.holds(&f));
        assert!(!w.holds(&Facts {
            plays: Some(3),
            ..f
        }));
    }

    /// An unknown word, or a value of the wrong type, is an error naming
    /// the word.
    #[test]
    fn a_wrong_word_or_value_is_an_error_naming_it() {
        let err = |pairs: &[(&str, Given)]| When::read(&given(pairs)).unwrap_err();
        assert!(err(&[("combo_atleast", Given::Number(1.0))]).contains("\"combo_atleast\""));
        assert!(err(&[("combo_at_least", Given::Text("200".into()))]).contains("combo_at_least"));
        assert!(err(&[("combo_at_least", Given::Number(1.5))]).contains("whole number"));
        assert!(err(&[("plays_below", Given::Number(-1.0))]).contains("plays_below"));
        assert!(err(&[("life", Given::Text("half".into()))]).contains("life is one of"));
        assert!(err(&[("favorite", Given::Text("yes".into()))]).contains("true or false"));
        assert!(err(&[("stretch", Given::Other)]).contains("stretch"));
    }

    /// What the studio writes reads back the same.
    #[test]
    fn its_lua_fields_name_every_condition() {
        let w = When::read(&given(&[
            ("combo_at_least", Given::Number(200.0)),
            ("life", Given::Texts(vec!["full".into(), "danger".into()])),
            ("favorite", Given::Bool(false)),
        ]))
        .unwrap();
        assert_eq!(
            w.lua_fields(),
            vec![
                ("combo_at_least".to_string(), "200".to_string()),
                ("life".to_string(), "{ \"danger\", \"full\" }".to_string()),
                ("favorite".to_string(), "false".to_string()),
            ]
        );
    }
}
