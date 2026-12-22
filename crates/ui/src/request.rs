//! What the UI asks of its shell. [`crate::Ui::handle`] returns requests
//! for the shell to carry out before its event handler returns: browsers
//! (Safari above all) refuse to start sound, open a picker, focus a field
//! for a phone's keyboard or open a window once the gesture's handler is
//! over (plan `ui-core`, P2; `AGENTS.md`). Where gestures are
//! required, a request that needs one made outside one (on a frame, from
//! a long press, a message) is refused and its screen told
//! ([`crate::Input::NeedsGesture`]); the others made outside an event are
//! queued for [`crate::Ui::take_requests`].

use std::sync::atomic::{AtomicU32, Ordering};

use crate::message::{Message, Param};

/// The kind of text a field takes (`inputmode`; a phone's keyboard).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InputMode {
    #[default]
    Text,
    Search,
    Numeric,
    Decimal,
    Url,
    Email,
}

/// What Enter does (`enterkeyhint`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EnterKey {
    #[default]
    Enter,
    Done,
    Go,
    Next,
    Search,
    Send,
}

/// How a field wants to be typed into.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InputHints {
    pub mode: InputMode,
    pub enter: EnterKey,
    /// In characters (Unicode scalar values); `None`: no limit.
    pub max_chars: Option<usize>,
}

/// A rectangle in CSS pixels: `[x, y, width, height]`, as
/// `set_ime_cursor_area` and a textarea's style take it.
pub type CssRect = [f32; 4];

/// The pointer's look over the surface (CSS `cursor`, winit's
/// `CursorIcon`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cursor {
    /// The UI draws its own pointer; the shell hides the system cursor.
    Hidden,
    #[default]
    Default,
    Pointer,
    Text,
    Grab,
    Grabbing,
}

/// What a shell broadcasts once [`UiRequest::CopyText`]'s text is on the
/// clipboard ([`copy_answer`]).
pub const TEXT_COPIED: &str = "TextCopied";

/// What a shell broadcasts where the clipboard refused
/// [`UiRequest::CopyText`]'s text (a browser with no clipboard for the
/// page, or one that does not let it write there; [`copy_answer`]).
pub const COPY_REFUSED: &str = "CopyRefused";

/// The parameter of [`TEXT_COPIED`] and [`COPY_REFUSED`] that says which
/// request they answer: its number ([`Copying::ask`]).
const COPY_NUMBER: &str = "number";

/// A number for a [`UiRequest::CopyText`] whose answer is waited for, no
/// two alike: a browser answers later, so that an answer to a request
/// made before it (another press, another dialog) is told from its own.
fn copy_number() -> u32 {
    static LAST: AtomicU32 = AtomicU32::new(0);
    LAST.fetch_add(1, Ordering::Relaxed).wrapping_add(1)
}

/// A shell's answer to the [`UiRequest::CopyText`] of `number`: the text
/// is on the clipboard (`copied`), or the clipboard refused it.
pub fn copy_answer(copied: bool, number: Option<u32>) -> Message {
    let answer = Message::new(if copied { TEXT_COPIED } else { COPY_REFUSED });
    match number {
        Some(n) => answer.with(COPY_NUMBER, Param::Int(n.into())),
        None => answer,
    }
}

/// Whether `message` answers the [`UiRequest::CopyText`] of `number`, and
/// if so whether the text was copied ([`copy_answer`]).
fn copy_answered(message: &Message, number: u32) -> Option<bool> {
    let copied = match message.name.as_str() {
        TEXT_COPIED => true,
        COPY_REFUSED => false,
        _ => return None,
    };
    (message.int(COPY_NUMBER) == Some(number.into())).then_some(copied)
}

/// A copy a screen asked for whose answer it still waits for: the one way
/// a screen learns what became of a [`UiRequest::CopyText`], so that it
/// says Copied only of a text that is on the clipboard. It waits for its
/// last request alone: an answer to an earlier press, or to another
/// screen's, is passed over.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Copying(Option<u32>);

impl Copying {
    /// The request that puts `text` on the clipboard, its answer waited
    /// for from now on (in the place of an earlier one's).
    pub fn ask(&mut self, text: String) -> UiRequest {
        let number = copy_number();
        self.0 = Some(number);
        UiRequest::CopyText(text, Some(number))
    }

    /// Whether `message` is the shell's word on the copy waited for, and
    /// if so whether the text was copied; nothing is waited for then.
    pub fn answered(&mut self, message: &Message) -> Option<bool> {
        let copied = copy_answered(message, self.0?)?;
        self.0 = None;
        Some(copied)
    }

    /// Whether `request`, which never reached the shell for want of a
    /// gesture ([`crate::Input::NeedsGesture`]; on the web a controller's
    /// press gives the clipboard none), is the copy waited for: no answer
    /// will come, so it was refused, and nothing is waited for then.
    pub fn refused(&mut self, request: &UiRequest) -> bool {
        let own = matches!(request, UiRequest::CopyText(_, number)
            if number.is_some() && *number == self.0);
        if own {
            self.0 = None;
        }
        own
    }
}

/// A request to the shell.
#[derive(Clone, Debug, PartialEq)]
pub enum UiRequest {
    /// Typing begins: the web focuses its hidden textarea at `caret` with
    /// this value and selection (UTF-16 offsets, `[anchor, focus]`) and
    /// these hints; desktop calls `set_ime_allowed(true)` and
    /// `set_ime_cursor_area`.
    StartTextInput {
        caret: CssRect,
        text: String,
        selection: [usize; 2],
        hints: InputHints,
    },
    StopTextInput,
    /// The caret moved: the textarea or the IME's candidate window
    /// follows it.
    SetImeCursorArea(CssRect),
    /// The field's text was changed by the UI, not by typing (cleared,
    /// an autocomplete picked): the web sets the textarea's value and
    /// selection (UTF-16). Desktop has nothing to do.
    SetText {
        text: String,
        selection: [usize; 2],
    },
    /// Open the file picker, for a folder or for files.
    PickFiles {
        folder: bool,
    },
    /// Open a link in a new tab or the system's browser.
    OpenUrl(String),
    /// Go to a route (`#/play?song=…`).
    Navigate(String),
    /// Return to the calling menu, or its logical parent on a direct launch.
    Back,
    /// Desktop only: the same orderly shutdown as closing the window.
    Quit,
    /// Web only: reload the page (a newer game, for a room whose
    /// authority is ahead, `ddi_room::UPDATE_REQUIRED`). Desktop passes
    /// it over.
    Reload,
    /// Make (or resume) the audio context. Placeholder until the screens
    /// that need it move over.
    StartAudio,
    SetCursor(Cursor),
    /// Put text on the clipboard. The shell answers with a broadcast of
    /// [`TEXT_COPIED`] once it is there, or of [`COPY_REFUSED`] where the
    /// system's clipboard would not take it ([`copy_answer`]), with the
    /// request's number where the asker waits for it ([`Copying`]).
    CopyText(String, Option<u32>),
    /// Read the clipboard and answer with [`crate::UiEvent::Paste`]
    /// (desktop: the web's textarea pastes by itself).
    Paste,
    /// Where the options screen shows the field's preview, in the
    /// surface's physical pixels `[x, y, w, h]`, or `None` when it shows
    /// none (hidden, or the screen gone): the shell draws the demo chart
    /// into the texture named
    /// [`crate::screens::options::FIELD_PREVIEW`] at that size. Sent when
    /// it changes.
    FieldPreview(Option<[f32; 4]>),
    /// The pre-start controls diagram, using the play's skin and bindings.
    ReceptorPreview(Option<crate::screens::prompt_controls::Picture>),
    /// A chooser's stills (`crate::screens::chooser`): each drawn once by
    /// a field preview of the shell's own, as Options' preview would draw
    /// those settings, kept for the session, and given to the painter as
    /// the image of its source; its source put in `drawn` once it is.
    /// Sent with no stills when the chooser goes: what is still to draw
    /// is given up.
    Stills(crate::screens::chooser::Stills),
    /// Speak an announcer's line (song select's: `select music intro`,
    /// a chosen song's comment; plan `announcers`, step 5): the
    /// shell plays it on the screen's sound where the announcer chosen
    /// has it (or, where it lacks the line's chain, the line asked with
    /// it: [`ddi_library::announcer::Asked`]), and says nothing otherwise.
    /// Never asks for a context: it speaks where one runs.
    Announce(ddi_library::announcer::Asked),
}

impl UiRequest {
    /// Of the requests that need a gesture, those a controller's press may
    /// start where the platform counts it as one (`MenuEvent::gesture`):
    /// audio (Chrome and Firefox let a pad press start it; the play screen
    /// relies on that). Opening a window, a picker, the keyboard or the
    /// clipboard needs transient activation (a key, a click, a touch's
    /// release), which a pad press never gives.
    pub fn pad_may_start(&self) -> bool {
        matches!(self, UiRequest::StartAudio)
    }

    /// Whether the shell must carry it out inside a user gesture's
    /// handler: creating or resuming an `AudioContext` and starting media,
    /// clicking a hidden file input, focusing the textarea (iOS raises the
    /// keyboard only then), opening a window, writing the clipboard.
    pub fn needs_gesture(&self) -> bool {
        matches!(
            self,
            UiRequest::StartTextInput { .. }
                | UiRequest::PickFiles { .. }
                | UiRequest::OpenUrl(_)
                | UiRequest::StartAudio
                | UiRequest::CopyText(..)
                | UiRequest::Paste
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn number(r: &UiRequest) -> Option<u32> {
        match r {
            UiRequest::CopyText(_, n) => *n,
            _ => None,
        }
    }

    #[test]
    fn a_copy_hears_its_last_requests_answer_alone_and_once() {
        let mut c = Copying::default();
        assert_eq!(c.answered(&copy_answer(true, None)), None, "none asked");
        let first = c.ask("a".into());
        let second = c.ask("a".into());
        assert_ne!(number(&first), number(&second));
        assert_eq!(c.answered(&copy_answer(false, number(&first))), None);
        assert_eq!(c.answered(&copy_answer(true, None)), None, "no number");
        assert_eq!(c.answered(&Message::new("Else")), None);
        let own = copy_answer(true, number(&second));
        assert_eq!(c.answered(&own), Some(true));
        assert_eq!(c.answered(&own), None, "once");
        let third = c.ask("a".into());
        assert_eq!(c.answered(&copy_answer(false, number(&third))), Some(false));
    }

    #[test]
    fn a_copy_that_never_left_is_refused() {
        let mut c = Copying::default();
        let first = c.ask("a".into());
        let second = c.ask("a".into());
        assert!(!c.refused(&first), "an earlier press's");
        assert!(!c.refused(&UiRequest::CopyText("a".into(), None)));
        assert!(!c.refused(&UiRequest::Paste));
        assert!(c.refused(&second));
        assert!(!c.refused(&second), "once");
        assert_eq!(c.answered(&copy_answer(true, number(&second))), None);
    }
}
