//! Noteskins on disk: the bundled ones (the index `xtask gen-noteskins`
//! writes, as the web reads it) and those in the `NoteSkins/` folder of
//! each StepMania root among the song folders, read in place and found as
//! the web's import finds skins (`ddi_noteskin::import::find_skins`).
//! Keys are the web's: `bundled:<game>/<name>` for a bundled skin,
//! `<game>/<name>` (lower case) for the player's, so the `noteskin`
//! setting means the same skin in both shells. The first folder holding
//! a skin wins, as for packs. Drawing them comes with play on desktop
//! (phase 9); for now the options list them.

use std::path::{Path, PathBuf};

use ddi_noteskin::bundled::Index;
use ddi_noteskin::import::{find_skins, kept_game};

/// A skin found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiskSkin {
    pub game: String,
    pub name: String,
    /// Its folder.
    pub dir: PathBuf,
    pub bundled: bool,
    /// The skin it is a color scheme of (bundled ones).
    pub variant_of: Option<String>,
}

impl DiskSkin {
    /// The key a Lua stop counts against: a color variant's against the
    /// skin it is a variant of (they share their Lua), as the web's.
    pub fn strike_key(&self) -> String {
        ddi_noteskin::bundled::strike_key(
            &self.game,
            &self.name,
            self.bundled,
            self.variant_of.as_deref(),
        )
    }

    /// The `noteskin` setting's value for it, as the web's.
    pub fn key(&self) -> String {
        ddi_noteskin::bundled::key(&self.game, &self.name, self.bundled)
    }
}

/// The bundled skins' index beside the assets
/// (`target/noteskins/index.json`, as Trunk builds it); `None` when it was
/// never generated.
pub fn read_index() -> Option<Index> {
    let assets = crate::images::assets();
    [
        assets.join("../target/noteskins/index.json"),
        assets.join("noteskins/index.json"),
    ]
    .iter()
    .find_map(|p| std::fs::read_to_string(p).ok())
    .and_then(|t| serde_json::from_str::<Index>(&t).ok())
}

/// The bundled skins, from [`read_index`]; none when it was never
/// generated.
pub fn bundled() -> Vec<DiskSkin> {
    let assets = crate::images::assets();
    read_index()
        .map(|i| i.skins)
        .unwrap_or_default()
        .into_iter()
        .map(|b| DiskSkin {
            dir: assets.join("noteskins").join(&b.path),
            game: b.folder.game,
            name: b.folder.name,
            bundled: true,
            variant_of: b.variant_of,
        })
        .collect()
}

/// The skins under `folder`'s `NoteSkins/` (a StepMania root), dance's
/// and the shared ones.
pub fn in_root(folder: &Path) -> Vec<DiskSkin> {
    let Some(dir) = super::child(folder, "NoteSkins") else {
        return Vec::new();
    };
    let paths: Vec<String> = super::files::walk(&dir)
        .listed
        .into_iter()
        .map(|l| format!("NoteSkins/{}", l.path))
        .collect();
    find_skins(&paths)
        .into_iter()
        .filter(|f| kept_game(&f.game))
        .map(|f| DiskSkin {
            dir: folder.join(&f.dir),
            game: f.game,
            name: f.name,
            bundled: false,
            variant_of: None,
        })
        .collect()
}

/// Every skin: the player's folders' (the first holding a skin wins),
/// then the bundled ones.
pub fn all(folders: &[PathBuf]) -> Vec<DiskSkin> {
    let mut out: Vec<DiskSkin> = Vec::new();
    for f in folders {
        for s in in_root(f) {
            if !out.iter().any(|o| o.key() == s.key()) {
                out.push(s);
            }
        }
    }
    out.extend(bundled());
    out
}

/// The run's strikes against skins' Lua, by [`DiskSkin::strike_key`]
/// (`ddi_noteskin::stops`: the shared rule).
#[derive(Default)]
struct Stops {
    strikes: ddi_noteskin::stops::Strikes,
    /// Loads that ended with no skin, with why (no strike: what a test
    /// that waited for a skin in vain says).
    failed: std::collections::HashMap<String, String>,
    /// Stops of the clock alone, with why (no strike either).
    clock: std::collections::HashMap<String, String>,
}

/// Skin `strike`'s load ended with no skin, because of `why`.
pub fn load_failed(strike: &str, why: &str) {
    ddi_log::warn!(
        target: "ddi::skin",
        skin = %ddi_noteskin::said::skin(strike),
        why = %ddi_noteskin::said::skin_text(strike, why),
        "not loaded"
    );
    if let Ok(mut s) = STOPS.lock() {
        s.failed.insert(strike.to_string(), why.to_string());
    }
}

static STOPS: std::sync::LazyLock<std::sync::Mutex<Stops>> =
    std::sync::LazyLock::new(Default::default);

/// Skin `strike`'s Lua stopped (at a load or in a play) by `cause`,
/// `why` saying so: what it comes to by the shared rule
/// (`ddi_noteskin::stops::Strikes`): the clock alone is no strike; the
/// next play tries again; at the second strike its Lua is off for the
/// run (the web's rule for a bundled skin; a skin on disk can change
/// under us, so it is not kept past the run).
pub fn lua_stopped(
    strike: &str,
    cause: ddi_noteskin::stops::Cause,
    why: &str,
) -> ddi_noteskin::stops::Verdict {
    use ddi_noteskin::stops::{Cause, Keeping, Verdict};
    let by = match cause {
        Cause::Clock => "clock",
        Cause::Skin => "skin",
    };
    ddi_log::warn!(
        target: "ddi::skin",
        skin = %ddi_noteskin::said::skin(strike),
        cause = by,
        why = %ddi_noteskin::said::skin_text(strike, why),
        "its Lua stopped"
    );
    let Ok(mut s) = STOPS.lock() else {
        return Verdict::NotHeld;
    };
    let verdict = s.strikes.stopped(strike, cause, why, Keeping::Run);
    if verdict == Verdict::NotHeld {
        s.clock.insert(strike.to_string(), why.to_string());
    }
    verdict
}

/// Every skin whose Lua stopped in this run, with why (the last time),
/// and whether it is off for the run (a stop of the clock alone is never
/// off): what a test that waited for a skin in vain says.
pub fn lua_stops() -> Vec<(String, String, bool)> {
    let Ok(s) = STOPS.lock() else {
        return Vec::new();
    };
    let mut out: Vec<(String, String, bool)> = s
        .strikes
        .struck()
        .into_iter()
        .chain(
            s.clock
                .iter()
                .map(|(k, why)| (k.clone(), format!("on the clock alone: {why}"), false)),
        )
        .chain(
            s.failed
                .iter()
                .map(|(k, why)| (k.clone(), format!("not loaded: {why}"), false)),
        )
        .collect();
    out.sort();
    out
}

/// Why skin `strike`'s Lua is off, when it is.
pub fn lua_off(strike: &str) -> Option<String> {
    STOPS.lock().ok()?.strikes.off(strike).map(str::to_string)
}

/// The dance and pump skins one can pick `(key, name)`, as the web
/// lists them:
/// the bundled ones first, then the player's, by name; Dito (the
/// default), its colors and `default` are chosen otherwise.
pub fn choices(skins: &[DiskSkin]) -> Vec<(String, String)> {
    ddi_noteskin::bundled::pickable(skins.iter().map(|s| ddi_noteskin::bundled::Candidate {
        game: &s.game,
        name: &s.name,
        bundled: s.bundled,
        variant: s.variant_of.is_some(),
        lua_off: lua_off(&s.strike_key()).is_some(),
    }))
}

/// The parameters skins declare, by key (`ddi_noteskin::params`).
pub type Parameters = std::collections::BTreeMap<String, Vec<ddi_noteskin::params::Parameter>>;

/// The parameters the skins of `choices` among `skins` declare, by key
/// (Dito's are built in).
pub fn parameters(skins: &[DiskSkin], choices: &[(String, String)]) -> Parameters {
    let folders = crate::play::skins::folders(skins);
    let keys: Vec<String> = choices.iter().map(|(k, _)| k.clone()).collect();
    // The player's first ([`all`]).
    let bundled = skins.iter().position(|s| s.bundled).unwrap_or(skins.len());
    ddi_noteskin::params::catalog(&folders, bundled, &keys)
}

/// The bundled skins and the parameters they declare, as a run reads
/// them once (the assets cannot change during a run): what drawing
/// Settings' pictures ahead lists (`crate::options::ahead_model`), read
/// on the frame it first opens and never again.
pub struct BundledOnce {
    pub skins: Vec<DiskSkin>,
    /// Every pickable bundled skin's ([`parameters`] of all of
    /// [`choices`]: their keys are the same whichever Lua is off).
    pub parameters: Parameters,
}

/// The run's [`BundledOnce`], read at the first asking.
pub fn bundled_once() -> &'static BundledOnce {
    static ONCE: std::sync::OnceLock<BundledOnce> = std::sync::OnceLock::new();
    ONCE.get_or_init(|| {
        let skins = bundled();
        let parameters = parameters(&skins, &choices(&skins));
        BundledOnce { skins, parameters }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_skins_lua_is_off_after_its_second_stop() {
        let skin = |name: &str, variant_of: Option<&str>| DiskSkin {
            game: "dance".into(),
            name: name.into(),
            dir: PathBuf::new(),
            bundled: true,
            variant_of: variant_of.map(str::to_string),
        };
        let base = skin("Strikes", None);
        let variant = skin("Strikes vivid", Some("Strikes"));
        // A variant's stops are its skin's.
        assert_eq!(variant.strike_key(), base.strike_key());
        use ddi_noteskin::stops::Cause;
        let cap = ddi_log::testing::capture("info");
        lua_stopped(&variant.strike_key(), Cause::Skin, "out of fuel");
        // Its warning says by whose fault (round LP).
        let warned = cap.take();
        assert_eq!(warned.len(), 1);
        assert_eq!(
            (warned[0].level, warned[0].message.as_str()),
            (ddi_log::Level::Warn, "its Lua stopped")
        );
        assert_eq!(
            warned[0].field("cause"),
            Some(&ddi_log::Value::Str("skin".into()))
        );
        assert_eq!(lua_off(&base.strike_key()), None);
        // The clock alone is never a strike (round LT).
        for _ in 0..3 {
            lua_stopped(&base.strike_key(), Cause::Clock, "took too long");
        }
        assert!(
            cap.take()
                .iter()
                .all(|r| { r.field("cause") == Some(&ddi_log::Value::Str("clock".into())) })
        );
        assert_eq!(lua_off(&base.strike_key()), None);
        lua_stopped(&base.strike_key(), Cause::Skin, "out of memory");
        assert_eq!(
            lua_off(&base.strike_key()).as_deref(),
            Some("out of memory")
        );
        let listed = choices(std::slice::from_ref(&base));
        assert_eq!(listed[0].1, "Strikes (with the game) (its Lua is off)");
    }

    /// Round LG2: an imported skin's Lua stop and failed load name it
    /// `imported`, its folder's name never, its file and line kept.
    #[test]
    fn an_imported_skins_stops_name_no_folder() {
        use ddi_noteskin::stops::Cause;
        let mine = DiskSkin {
            game: "dance".into(),
            name: "Someone's Skin".into(),
            dir: PathBuf::new(),
            bundled: false,
            variant_of: None,
        };
        let cap = ddi_log::testing::capture("info");
        lua_stopped(
            &mine.strike_key(),
            Cause::Skin,
            "/NoteSkins/dance/Someone's Skin/NoteSkin.lua:7: attempt to index a nil value",
        );
        load_failed(
            &mine.strike_key(),
            "its Lua stopped while reading (/NoteSkins/dance/Someone's Skin/x.lua:1: boom)",
        );
        let records = cap.take();
        assert_eq!(records.len(), 2, "{records:#?}");
        for r in &records {
            let line = r.line();
            assert!(!line.to_lowercase().contains("someone"), "{line}");
            assert_eq!(
                r.field("skin"),
                Some(&ddi_log::Value::Str("imported".into()))
            );
            assert!(line.contains("/NoteSkins/dance/imported/"), "{line}");
        }
    }

    #[test]
    fn a_stepmania_roots_skins_are_listed_with_the_webs_keys() {
        let root = std::env::temp_dir()
            .join("ddi-library-tests")
            .join(format!("skins-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for p in [
            "NoteSkins/dance/Metal/NoteSkin.lua",
            "NoteSkins/dance/Metal/metrics.ini",
            "NoteSkins/dance/default/metrics.ini",
            "NoteSkins/dance/default/Down Tap Note.png",
            "NoteSkins/common/common/metrics.ini",
            "NoteSkins/pump/Old/metrics.ini",
            "Songs/Pack/Song/s.sm",
        ] {
            let path = root.join(p);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, b"x").unwrap();
        }
        let skins = in_root(&root);
        let keys: Vec<String> = skins.iter().map(DiskSkin::key).collect();
        assert!(keys.contains(&"dance/metal".to_string()), "{keys:?}");
        assert!(keys.contains(&"common/common".to_string()), "{keys:?}");
        // Pump skins are kept for the pump layouts; `default` is not one
        // to pick.
        assert!(keys.contains(&"pump/old".to_string()), "{keys:?}");
        let metal = skins.iter().find(|s| s.name == "Metal").unwrap();
        assert_eq!(metal.dir, root.join("NoteSkins/dance/Metal"));
        // Listed as the web lists them: `default` and `common` are not
        // chosen by name.
        let picked = choices(&skins);
        assert_eq!(
            picked,
            vec![
                ("dance/metal".into(), "Metal".into()),
                ("pump/old".into(), "Old".into())
            ]
        );
        // The same root twice: listed once.
        assert_eq!(
            all(&[root.clone(), root.clone()]).len(),
            skins.len() + bundled().len()
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
