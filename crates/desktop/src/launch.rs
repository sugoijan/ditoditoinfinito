//! How the game was launched, decided first, before the folder's lock
//! and the settings (plan `steam`, "Launch and offline recovery"): which
//! profile the run opens ([`crate::profile`]) and which platform services
//! it has (`ddi_platform::services`).
//!
//! One mode resolves: [`Mode::Standalone`], the game on its own, with no
//! platform services. Nothing on the command line, in the environment or
//! beside the executable changes that; nothing is looked for and nothing
//! is loaded.

use std::sync::OnceLock;

use crate::profile::Profile;

/// How the game was launched.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Mode {
    /// The game on its own.
    Standalone,
}

/// A launch resolved.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Launch {
    pub mode: Mode,
}

impl Launch {
    /// The profile the run opens.
    pub fn profile(self) -> Profile {
        match self.mode {
            Mode::Standalone => Profile::Standalone,
        }
    }
}

/// The launch the run's arguments make (the executable's place and the
/// environment are not read): standalone, whatever they say.
pub fn resolve(_args: &[String]) -> Launch {
    Launch {
        mode: Mode::Standalone,
    }
}

static LAUNCH: OnceLock<Launch> = OnceLock::new();

/// Resolves the run's launch once, the first thing the window's run and
/// every utility run do ([`crate::prepare`]), and installs its services
/// on this thread: none, for the standalone game.
pub fn start(args: &[String]) -> Launch {
    let launch = *LAUNCH.get_or_init(|| resolve(args));
    match launch.mode {
        Mode::Standalone => {
            ddi_platform::services::install(std::rc::Rc::new(ddi_platform::services::NoServices))
        }
    }
    launch
}

/// The run's launch: as [`start`] resolved it, standalone before.
pub fn current() -> Launch {
    LAUNCH.get().copied().unwrap_or(Launch {
        mode: Mode::Standalone,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standalone_is_the_only_launch_whatever_the_run_is_given() {
        let given: &[&[&str]] = &[
            &[],
            &["--steam"],
            &["--steam", "--screen", "select"],
            &["--launch", "store"],
            &["--package-info"],
            &["-steam", "steam://run/0"],
        ];
        for args in given {
            let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
            assert_eq!(resolve(&args).mode, Mode::Standalone, "{args:?}");
            assert_eq!(resolve(&args).profile(), Profile::Standalone);
        }
        assert_eq!(current().mode, Mode::Standalone);
        assert_eq!(start(&["--steam".to_string()]).mode, Mode::Standalone);
        assert_eq!(current().mode, Mode::Standalone);
        assert_eq!(crate::profile::current(), Profile::Standalone);
        let services = ddi_platform::services::current();
        assert_eq!(services.identity(), ddi_platform::services::Identity::None);
        assert_eq!(
            services.capabilities(),
            ddi_platform::services::Capabilities::NONE
        );
    }
}
