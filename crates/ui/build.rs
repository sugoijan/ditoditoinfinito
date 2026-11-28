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
    platforms: Vec<String>,
    desktop: String,
    web: String,
    play: bool,
}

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
            (kind, default) => panic!("{SOURCE}: {}: kind {kind} with default {default}", e.key),
        };
        for p in &e.platforms {
            assert!(
                p == "web" || p == "desktop",
                "{SOURCE}: {}: platform {p}",
                e.key
            );
        }
        let _ = writeln!(
            out,
            "    Entry {{ key: {:?}, group: {:?}, name: {:?}, line: {:?}, kind: {kind}, \
             web: {}, desktop: {}, desktop_flag: {:?}, web_address: {:?}, play: {} }},",
            e.key,
            e.group,
            e.name,
            e.line,
            e.platforms.iter().any(|p| p == "web"),
            e.platforms.iter().any(|p| p == "desktop"),
            e.desktop,
            e.web,
            e.play,
        );
    }
    out.push_str("];\n");
    let path =
        std::path::Path::new(&std::env::var("OUT_DIR").expect("OUT_DIR")).join("experimental.rs");
    std::fs::write(path, out).expect("experimental.rs");
}
