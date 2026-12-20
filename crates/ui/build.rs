//! Turns `src/state/experimental.toml` into a Rust table
//! (`$OUT_DIR/experimental.rs`): the experimental settings screen's
//! entries, read here so the game carries no TOML parser. Each key's
//! binding to its setting is in `crate::state::experimental`, whose tests
//! hold the two to each other.

use std::fmt::Write;

use serde::Deserialize;

const SOURCE: &str = "src/state/experimental.toml";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    entry: Vec<Entry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    key: String,
    group: String,
    name: String,
    line: String,
    kind: String,
    default: toml::Value,
    #[serde(default)]
    choices: Vec<u32>,
    /// A named choice's options, in the order shown (`kind = "choice"`).
    #[serde(default)]
    options: Vec<Named>,
    platforms: Vec<String>,
    desktop: String,
    web: String,
    play: bool,
    #[serde(default)]
    actions: Vec<Action>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Named {
    id: String,
    label: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Action {
    id: String,
    label: String,
    done: String,
    platforms: Vec<String>,
}

/// The levels a "level" entry offers, the most severe first.
const LEVELS: [&str; 5] = ["error", "warn", "info", "debug", "trace"];

fn main() {
    println!("cargo::rerun-if-changed={SOURCE}");
    let text = std::fs::read_to_string(SOURCE).expect(SOURCE);
    let file: File = toml::from_str(&text).unwrap_or_else(|e| panic!("{SOURCE}: {e}"));
    let mut out = String::from(
        "/// The entries of `experimental.toml`, in its order.\n\
         pub const ENTRIES: &[Entry] = &[\n",
    );
    let mut keys = std::collections::HashSet::new();
    for e in &file.entry {
        assert!(keys.insert(e.key.clone()), "{SOURCE}: {} twice", e.key);
        let kind = match (e.kind.as_str(), &e.default) {
            ("choice", toml::Value::String(default)) => {
                assert!(e.choices.is_empty(), "{SOURCE}: {}: a choice's are its options", e.key);
                assert!(
                    e.options.len() >= 2 && e.options.iter().any(|o| &o.id == default),
                    "{SOURCE}: {}: two options at least, the default among them",
                    e.key
                );
                let mut ids = std::collections::HashSet::new();
                assert!(
                    e.options.iter().all(|o| ids.insert(&o.id) && !o.label.is_empty()),
                    "{SOURCE}: {}: options unique and labeled",
                    e.key
                );
                let options: Vec<String> = e
                    .options
                    .iter()
                    .map(|o| format!("({:?}, {:?})", o.id, o.label))
                    .collect();
                format!(
                    "Kind::Choice {{ default: {:?}, options: &[{}] }}",
                    default,
                    options.join(", ")
                )
            }
            ("switch", toml::Value::Boolean(on)) => {
                assert!(e.choices.is_empty(), "{SOURCE}: {}: a switch has no choices", e.key);
                format!("Kind::Switch {{ default: {on} }}")
            }
            ("gigabytes", toml::Value::Integer(gb)) => {
                let gb = u32::try_from(*gb).expect("a size in gigabytes");
                assert!(
                    e.choices.contains(&gb) && e.choices.windows(2).all(|w| w[0] < w[1]),
                    "{SOURCE}: {}: choices rising, the default among them",
                    e.key
                );
                format!(
                    "Kind::Gigabytes {{ default: {gb}, choices: &{:?} }}",
                    e.choices
                )
            }
            ("level", toml::Value::String(level)) => {
                assert!(e.choices.is_empty(), "{SOURCE}: {}: a level's choices are fixed", e.key);
                assert!(LEVELS.contains(&level.as_str()), "{SOURCE}: {}: level {level}", e.key);
                format!("Kind::Level {{ default: {:?} }}", level)
            }
            (kind, default) => panic!("{SOURCE}: {}: kind {kind} with default {default}", e.key),
        };
        assert!(
            e.options.is_empty() || e.kind == "choice",
            "{SOURCE}: {}: options are a choice's",
            e.key
        );
        let platforms = e.platforms.iter().chain(e.actions.iter().flat_map(|a| &a.platforms));
        for p in platforms {
            assert!(
                p == "web" || p == "desktop",
                "{SOURCE}: {}: platform {p}",
                e.key
            );
        }
        for a in &e.actions {
            assert!(
                a.platforms.iter().all(|p| e.platforms.contains(p)),
                "{SOURCE}: {}: action {} where the entry is not",
                e.key,
                a.id
            );
        }
        let actions: Vec<String> = e
            .actions
            .iter()
            .map(|a| {
                format!(
                    "Action {{ id: {:?}, label: {:?}, done: {:?}, web: {}, desktop: {} }}",
                    a.id,
                    a.label,
                    a.done,
                    a.platforms.iter().any(|p| p == "web"),
                    a.platforms.iter().any(|p| p == "desktop"),
                )
            })
            .collect();
        let _ = writeln!(
            out,
            "    Entry {{ key: {:?}, group: {:?}, name: {:?}, line: {:?}, kind: {kind}, \
             web: {}, desktop: {}, desktop_flag: {:?}, web_address: {:?}, play: {}, \
             actions: &[{}] }},",
            e.key,
            e.group,
            e.name,
            e.line,
            e.platforms.iter().any(|p| p == "web"),
            e.platforms.iter().any(|p| p == "desktop"),
            e.desktop,
            e.web,
            e.play,
            actions.join(", "),
        );
    }
    out.push_str("];\n");
    let path =
        std::path::Path::new(&std::env::var("OUT_DIR").expect("OUT_DIR")).join("experimental.rs");
    std::fs::write(path, out).expect("experimental.rs");
}
