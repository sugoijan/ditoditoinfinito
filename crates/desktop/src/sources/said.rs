//! What the sources' records say (round LG3, `docs/plans/logging.md`):
//! a plugin by its manifest's id (its author's), a folder in `plugins/`
//! that is no plugin by no name (a person may have typed it: the
//! maintainer's decision of 2026-12-10), and what failed by its kind,
//! never what a plugin or This computer said of it, which may name a
//! person's folder or file (the Find songs page shows those words to the
//! person, in its Details).

use ddi_source_host::host::{Failure, HostFailure, Stop};
use ddi_source_host::installed::Problem;

/// Why a folder in `plugins/` is no plugin, by its kind alone.
pub fn refused(problem: &Problem) -> &'static str {
    match problem {
        Problem::NoManifest(_) => "no manifest",
        Problem::Manifest(_) => "manifest not taken",
        Problem::NotItsFolder => "manifest of another folder",
        Problem::NoExecutable(_) => "no executable",
    }
}

/// An operation's failure by its kind: a plugin's code, or the host's.
pub fn failure(failure: &Failure) -> String {
    match failure {
        Failure::Plugin { code, .. } => format!("{code:?}"),
        Failure::Host(h) => host_failure(h).to_string(),
    }
}

fn host_failure(h: &HostFailure) -> &'static str {
    match h {
        HostFailure::NotInstalled => "NotInstalled",
        HostFailure::SwitchedOff => "SwitchedOff",
        HostFailure::OffForTheRun => "OffForTheRun",
        HostFailure::Unsupported => "Unsupported",
        HostFailure::Busy => "Busy",
        HostFailure::Cancelled => "Cancelled",
        HostFailure::Start(_) => "Start",
        HostFailure::TimedOut => "TimedOut",
        HostFailure::Crashed => "Crashed",
        HostFailure::Misbehaved(_) => "Misbehaved",
        HostFailure::Incompatible { .. } => "Incompatible",
        HostFailure::TooLarge => "TooLarge",
        HostFailure::Unreadable(_) => "Unreadable",
        HostFailure::Stopped => "Stopped",
    }
}

/// Why a plugin's process ended, by its kind (a crash's exit status is
/// the system's number, `status`).
pub fn stop(stop: &Stop) -> &'static str {
    match stop {
        Stop::Idle => "Idle",
        Stop::Asked => "Asked",
        Stop::Exited => "Exited",
        Stop::Crashed(_) => "Crashed",
        Stop::TimedOut => "TimedOut",
        Stop::Misbehaved(_) => "Misbehaved",
        Stop::Incompatible { .. } => "Incompatible",
        Stop::InvalidHello(_) => "InvalidHello",
        Stop::StartFailed(_) => "StartFailed",
        Stop::ProgramChanged => "ProgramChanged",
    }
}

/// A crash's exit status, where the system gave one.
pub fn status(stop: &Stop) -> &str {
    match stop {
        Stop::Crashed(Some(s)) => s,
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder named after someone in a data folder's `plugins/`: the
    /// record that says it is no plugin names no folder.
    #[test]
    fn a_folder_that_is_no_plugin_is_said_by_no_name() {
        let home = std::env::temp_dir().join(format!("ddi-said-plugins-{}", std::process::id()));
        let plugins = home.join("plugins");
        let someone = plugins.join("someone");
        std::fs::create_dir_all(&someone).unwrap();
        std::fs::write(someone.join("plugin.toml"), "id = \"someone\"\nnot = [").unwrap();
        std::fs::create_dir_all(plugins.join("someone else")).unwrap();
        let cap = ddi_log::testing::capture("debug");
        let taken = super::super::taken(&plugins);
        let r = cap.take();
        let _ = std::fs::remove_dir_all(&home);
        assert!(taken.is_empty());
        assert_eq!(r.len(), 2, "{r:?}");
        for r in &r {
            assert_eq!(r.target, "ddi::sources");
            assert_eq!(r.message, "a folder in plugins/ is no plugin");
            assert!(!r.line().contains("someone"), "{}", r.line());
        }
        let kinds: Vec<_> = r.iter().map(|r| r.field("problem").cloned()).collect();
        assert!(kinds.contains(&Some(ddi_log::Value::Str("no manifest".into()))));
        assert!(kinds.contains(&Some(ddi_log::Value::Str("manifest not taken".into()))));
    }

    /// What a plugin or This computer said of a failure (a person's
    /// file, an item's path) is never in its record.
    #[test]
    fn a_failure_is_said_by_its_kind() {
        let f = Failure::Plugin {
            code: ddi_source_host::protocol::FailCode::NotFound,
            detail: Some("/Users/someone/Songs/x.sm".into()),
        };
        assert_eq!(failure(&f), "NotFound");
        assert_eq!(
            failure(&Failure::Host(HostFailure::Start("/Users/someone".into()))),
            "Start"
        );
        assert_eq!(stop(&Stop::Misbehaved("someone".into())), "Misbehaved");
        assert_eq!(
            status(&Stop::Crashed(Some("exit status: 3".into()))),
            "exit status: 3"
        );
    }
}
