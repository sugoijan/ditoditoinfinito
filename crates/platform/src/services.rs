//! What a platform the game is launched from may offer beside the
//! shells' own (plan `steam`, "Package and adapter"): who is playing, an
//! overlay of its own, a text entry for controllers, goals it keeps.
//! Every shell has [`NoServices`] today: the web never installs another,
//! and desktop installs it for the one launch mode it resolves
//! (`ddi_desktop::launch`). What the game does never depends on more than
//! [`Services::capabilities`] says.

use std::cell::RefCell;
use std::rc::Rc;

/// Who is playing, as the platform says.
#[derive(Copy, Clone, PartialEq, Eq, Hash)]
pub enum Identity {
    /// No platform tells players apart: the web, the standalone game.
    None,
    /// The platform's local account: its id, opaque to the game, and the
    /// account's generation, raised each time the account changes during
    /// the run (what was asked under an older one is dropped).
    Known { account: u64, generation: u32 },
    /// The platform should know the player and cannot say now.
    Unknown,
}

/// A known account's without its id, which is the player's own business:
/// never in a record or in what is printed.
impl std::fmt::Debug for Identity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Identity::None => f.write_str("None"),
            Identity::Known { generation, .. } => f
                .debug_struct("Known")
                .field("generation", generation)
                .finish_non_exhaustive(),
            Identity::Unknown => f.write_str("Unknown"),
        }
    }
}

/// What a platform's services can do now. All off is the game alone.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Capabilities {
    /// Goals earned are kept by the platform too ([`Services::unlock`]).
    pub achievements: bool,
    /// The platform draws an overlay over the game
    /// ([`Event::OverlayShown`]).
    pub overlay: bool,
    /// The platform's own text entry for controllers
    /// ([`Services::request_text_entry`]).
    pub text_entry: bool,
    /// The platform vouches for the player's identity to our server.
    pub online_identity: bool,
}

impl Capabilities {
    /// None at all.
    pub const NONE: Capabilities = Capabilities {
        achievements: false,
        overlay: false,
        text_entry: false,
        online_identity: false,
    };
}

/// A text field that asks for the platform's text entry: where it is in
/// the window, in physical pixels, and whether it takes one line.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct TextField {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub multiline: bool,
}

/// What the platform tells the game, as [`Services::poll`] hands it over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// The platform's overlay came up over the game.
    OverlayShown,
    /// It went away.
    OverlayHidden,
    /// The player's account changed, or became known or unknown
    /// ([`Services::identity`] says which): what was asked for an older
    /// generation is dropped.
    AccountChanged { generation: u32 },
    /// The text entry closed with this text (`None`: dismissed).
    TextEntered(Option<String>),
}

/// The platform's services, as a shell installs them ([`install`]). The
/// platform is asked in [`Services::poll`], which a shell calls once a
/// frame: everything else answers as of the last one.
pub trait Services {
    fn identity(&self) -> Identity;
    fn capabilities(&self) -> Capabilities;
    /// A goal earned, by its stable id: the request's own id, which
    /// [`Services::done`] tells the end of, where the platform took it (it
    /// keeps it where [`Capabilities::achievements`] says it does).
    fn unlock(&self, goal: &str) -> Option<u64>;
    /// Whether the platform's overlay is over the game now.
    fn overlay_shown(&self) -> bool;
    /// Asks for the platform's text entry over `field`: the request's id,
    /// as [`Services::unlock`] gives one, where it opens one (its text
    /// comes as [`Event::TextEntered`]).
    fn request_text_entry(&self, field: TextField) -> Option<u64>;
    /// What happened since the last poll, in order.
    fn poll(&self) -> Vec<Event>;
    /// Requests done since the last call, `(id, taken)`, each by the id it
    /// was given as it was made: what was asked for the player's account
    /// as it is now, never for an older one's generation. A bounded number
    /// is kept, so a caller that makes requests asks for these as it
    /// polls.
    fn done(&self) -> Vec<(u64, bool)> {
        Vec::new()
    }
    /// How many events were dropped so far because too many waited for a
    /// poll: never the account's last change, and what is so now
    /// ([`Services::identity`], [`Services::overlay_shown`]) is right
    /// whatever was dropped.
    fn events_dropped(&self) -> u64 {
        0
    }
}

/// No platform: no identity, no capability, nothing taken, nothing told.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct NoServices;

impl Services for NoServices {
    fn identity(&self) -> Identity {
        Identity::None
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities::NONE
    }

    fn unlock(&self, _goal: &str) -> Option<u64> {
        None
    }

    fn overlay_shown(&self) -> bool {
        false
    }

    fn request_text_entry(&self, _field: TextField) -> Option<u64> {
        None
    }

    fn poll(&self) -> Vec<Event> {
        Vec::new()
    }
}

thread_local! {
    static SERVICES: RefCell<Rc<dyn Services>> = RefCell::new(Rc::new(NoServices));
}

/// Makes `services` the ones [`current`] gives on this thread.
pub fn install(services: Rc<dyn Services>) {
    SERVICES.with(|s| *s.borrow_mut() = services);
}

/// The services installed on this thread ([`NoServices`] until a shell
/// installs others).
pub fn current() -> Rc<dyn Services> {
    SERVICES.with(|s| s.borrow().clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_account_s_id_is_not_printed() {
        let known = Identity::Known {
            account: 76_001,
            generation: 3,
        };
        assert_eq!(format!("{known:?}"), "Known { generation: 3, .. }");
        assert_eq!(format!("{:?}", Identity::Unknown), "Unknown");
        assert_eq!(format!("{:?}", Identity::None), "None");
    }

    #[test]
    fn no_services_offer_nothing_and_take_nothing() {
        let s = current();
        assert_eq!(s.identity(), Identity::None);
        assert_eq!(s.capabilities(), Capabilities::NONE);
        assert_eq!(Capabilities::default(), Capabilities::NONE);
        assert_eq!(s.unlock("FREEPLAY_CLEAR"), None);
        assert!(!s.overlay_shown());
        let field = TextField {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 20.0,
            multiline: false,
        };
        assert_eq!(s.request_text_entry(field), None);
        assert!(s.poll().is_empty());
        assert!(s.done().is_empty());
        assert_eq!(s.events_dropped(), 0);
        install(Rc::new(NoServices));
        assert_eq!(current().identity(), Identity::None);
    }
}
