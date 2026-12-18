//! The built-in announcer read for the study page as the game reads it:
//! its files found by the library's scan, its `announcer.ini` and
//! `announcer.lua` read by the library's pool, each language resolved,
//! and every sound decoded and its tail measured as the game does
//! (`voice-tail-v0`). `assets/announcers/` is only read.
//!
//! ```sh
//! cargo run -p ddi-director-study --bin pack
//! ```
//!
//! Writes `target/announcer-director/builtin.json`: the scan (as the
//! page's own scan of a folder gives it), each sound's length and voiced
//! length, what each sound says (the voices' `PROVENANCE.toml`s'
//! `[said]`), and the provisional lines of `tools/announcer-design/
//! pack.toml` (round AV3): their texts, and their sounds where `kokoro.py
//! --out target/announcer-director/kokoro pack --provisional` made them. With `--fixture PATH`, also the golden tests' pack: the
//! English voice as a director's pack.

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    if let Err(e) = native::main() {
        eprintln!("pack: {e}");
        std::process::exit(1);
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use ddi_director_study::packs::{self, PackInput, ScanInput};
    use serde::Serialize;
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};

    fn root() -> PathBuf {
        let up = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../..");
        up.canonicalize().unwrap_or(up)
    }

    fn walk(dir: &Path, base: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
        let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
            .map_err(|e| format!("{}: {e}", dir.display()))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .collect();
        entries.sort();
        for p in entries {
            if p.is_dir() {
                walk(&p, base, out)?;
            } else {
                out.push(p.strip_prefix(base).unwrap_or(&p).to_path_buf());
            }
        }
        Ok(())
    }

    #[derive(Serialize)]
    struct Builtin {
        /// Where the page fetches the sounds from, before their paths.
        base: &'static str,
        scan: packs::Scanned,
        lengths: BTreeMap<String, (f64, f64)>,
        /// What each sound says, by its path under `base`.
        said: BTreeMap<String, String>,
        /// The English voice's provisional lines, for the draft's new
        /// moments: never bundled.
        provisional: Provisional,
    }

    #[derive(Serialize)]
    struct Provisional {
        /// Where their sounds are fetched from, before their paths.
        base: &'static str,
        lines: Vec<ProvisionalLine>,
    }

    #[derive(Serialize)]
    struct ProvisionalLine {
        line: String,
        takes: Vec<ProvisionalTake>,
    }

    #[derive(Serialize)]
    struct ProvisionalTake {
        text: String,
        /// Its sound, where it was made, with its lengths.
        #[serde(skip_serializing_if = "Option::is_none")]
        file: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        length: Option<f64>,
        #[serde(skip_serializing_if = "Option::is_none")]
        voiced: Option<f64>,
    }

    /// What each sound of a voice says, from its `PROVENANCE.toml`.
    fn said(base: &Path, voice: &str, out: &mut BTreeMap<String, String>) -> Result<(), String> {
        #[derive(serde::Deserialize)]
        struct Provenance {
            #[serde(default)]
            said: BTreeMap<String, String>,
        }
        let path = base.join(voice).join("PROVENANCE.toml");
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let p: Provenance =
            toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        for (file, words) in p.said {
            out.insert(format!("{voice}/{file}"), words);
        }
        Ok(())
    }

    /// `pack.toml`'s provisional lines, with the sounds made of them.
    fn provisional(root: &Path) -> Result<Provisional, String> {
        #[derive(serde::Deserialize)]
        struct PackFile {
            name: String,
        }
        let toml_path = root.join("tools/announcer-design/pack.toml");
        let text = std::fs::read_to_string(&toml_path)
            .map_err(|e| format!("{}: {e}", toml_path.display()))?;
        let name = toml::from_str::<PackFile>(&text)
            .map_err(|e| format!("{}: {e}", toml_path.display()))?
            .name;
        let lines = ddi_director_study::files::provisional(&text)?;
        let made = root.join("target/announcer-director/kokoro");
        // kokoro.py's record of what it made: each sound's line and text.
        let state: serde_json::Value = std::fs::read_to_string(made.join("state.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        let pack = format!("{name} provisional");
        let mut out = Vec::new();
        for p in lines {
            let mut takes = Vec::new();
            for (i, t) in p.texts.iter().enumerate() {
                let rel = state["pack"].as_object().and_then(|m| {
                    m.iter()
                        .find(|(_, r)| {
                            r["pack"] == pack.as_str()
                                && r["folder"] == p.folder.as_str()
                                && r["text_index"] == i + 1
                        })
                        .map(|(rel, _)| rel.clone())
                });
                let mut take = ProvisionalTake {
                    text: t.clone(),
                    file: None,
                    length: None,
                    voiced: None,
                };
                if let Some(rel) = rel
                    && let Ok(bytes) = std::fs::read(made.join(&rel))
                {
                    let a = ddi_platform::decode_all::decode(&bytes, Some("mp3"))
                        .map_err(|e| format!("{rel}: {e:?}"))?;
                    let (length, voiced) = packs::voiced(&a.channels, a.sample_rate);
                    take.file = Some(rel);
                    take.length = Some(round(length));
                    take.voiced = Some(round(voiced));
                }
                takes.push(take);
            }
            out.push(ProvisionalLine {
                line: p.folder,
                takes,
            });
        }
        Ok(Provisional {
            base: "/target/announcer-director/kokoro/",
            lines: out,
        })
    }

    /// Milliseconds are enough, and keep the files stable.
    fn round(s: f64) -> f64 {
        (s * 1000.0).round() / 1000.0
    }

    pub fn main() -> Result<(), String> {
        let args: Vec<String> = std::env::args().collect();
        let fixture = args
            .iter()
            .position(|a| a == "--fixture")
            .and_then(|i| args.get(i + 1))
            .map(PathBuf::from);
        let root = root();
        let base = root.join("assets/announcers");
        let mut files = Vec::new();
        walk(&base.join("Clank"), &base, &mut files)?;
        let mut listed = Vec::new();
        let mut texts = BTreeMap::new();
        let mut lengths = BTreeMap::new();
        for rel in &files {
            let path = base.join(rel);
            let name = rel.to_string_lossy().replace('\\', "/");
            let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            let lower = name.to_ascii_lowercase();
            if lower.ends_with("announcer.ini") || lower.ends_with("announcer.lua") {
                texts.insert(name.clone(), String::from_utf8_lossy(&bytes).into_owned());
            }
            if lower.ends_with(".mp3") || lower.ends_with(".ogg") || lower.ends_with(".opus") {
                let ext = lower.rsplit('.').next();
                let a = ddi_platform::decode_all::decode(&bytes, ext)
                    .map_err(|e| format!("{}: {e:?}", path.display()))?;
                let (length, voiced) = packs::voiced(&a.channels, a.sample_rate);
                lengths.insert(name.clone(), (round(length), round(voiced)));
            }
            listed.push((name, bytes.len() as u64));
        }
        let scan = packs::scan(&ScanInput {
            files: listed,
            texts,
            root: "root".into(),
            game: "en".into(),
        });
        let english = scan
            .packs
            .first()
            .and_then(|p| p.resolved.get("en"))
            .cloned()
            .ok_or("the built-in pack has no English voice")?;
        let out = root.join("target/announcer-director");
        std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
        let mut words = BTreeMap::new();
        said(&base, "Clank/en", &mut words)?;
        said(&base, "Clank/ja", &mut words)?;
        let provisional = provisional(&root)?;
        let made = provisional
            .lines
            .iter()
            .flat_map(|l| &l.takes)
            .filter(|t| t.file.is_some())
            .count();
        println!(
            "provisional lines: {}, sounds made of them: {made}",
            provisional.lines.len()
        );
        let builtin = Builtin {
            base: "/assets/announcers/",
            scan,
            lengths: lengths.clone(),
            said: words,
            provisional,
        };
        let path = out.join("builtin.json");
        let json = serde_json::to_string(&builtin).map_err(|e| e.to_string())?;
        std::fs::write(&path, json).map_err(|e| format!("{}: {e}", path.display()))?;
        println!("wrote {}", path.display());
        if let Some(path) = fixture {
            let made = packs::make(&PackInput {
                name: "The built-in pack's English voice, measured".into(),
                lines: english,
                lengths,
                stepmania_only: false,
                line_marks: BTreeMap::new(),
                take_marks: BTreeMap::new(),
            });
            let json = serde_json::to_string_pretty(&made.pack).map_err(|e| e.to_string())?;
            std::fs::write(&path, json + "\n").map_err(|e| format!("{}: {e}", path.display()))?;
            println!("wrote {}", path.display());
        }
        Ok(())
    }
}
