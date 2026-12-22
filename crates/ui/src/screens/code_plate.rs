//! Desktop's sign-in code on a plate of its own (round SF; one component
//! since round DC): the attempt's code large in the theme's face, grouped
//! as the browser's page asks for it, on a plate the width of its place;
//! at its right end, small, Copy, or Copied for [`COPIED_FOR`] seconds
//! once the code is on the clipboard: pressed (a click, a tap, Enter, a
//! pad's confirm), the screen that shows it asks its shell to copy the
//! code (`UiRequest::CopyText`), and says what became of it on the
//! shell's word ([`Copied`]): where the clipboard refused it, a sentence
//! under the plate ([`refusal`]), the code still there to read and type.
//! The sign-in dialog, the Twitch access trip's dialog
//! ([`super::online_home::SignInDialog`]) and an invite's page
//! ([`super::online`], through the page's [`super::page::Block::Code`])
//! draw it alike.

use ddi_actor::Actor;
use ddi_l10n::UiText;
use ddi_l10n::msg::{common, room as m};

use super::Env;
use crate::look::{self, Spec, call};
use crate::message::Message;
use crate::request::{Copying, UiRequest};

/// How long the plate says the code was copied, in seconds.
pub const COPIED_FOR: f64 = 2.0;
/// The plate's height.
pub const CODE_H: f32 = 64.0;

/// The plate's actors: the plate (`name`, what is pressed), the code
/// (`Code.Text`) and its small words (`Code.Hint`), both decorations of
/// it; centered at `[cx, cy]`, `w` wide. `code` as shown (grouped).
pub fn plate(env: &Env, name: &str, code: &str, copied: bool, [cx, cy]: [f32; 2], w: f32) -> Vec<Actor> {
    let plate = env.component("Button", "Button", &Spec::new([w, CODE_H], ""), name, [cx, cy]);
    let shown: String = UiText::data(code).into();
    let mut text = look::tracked(env.text("Code.Text", &shown, 34.0, 700, "Text"), 160);
    call(&mut text, "xy", &[cx, cy]);
    text.decoration = true;
    let hint: String = words(copied).into();
    let mut hint = super::right(
        env.text("Code.Hint", &hint, 12.0, 600, "Muted"),
        cx + w / 2.0 - 14.0,
        cy,
    );
    hint.decoration = true;
    vec![plate, text, hint]
}

/// The sentence under the plate where the clipboard refused the code.
pub fn refusal() -> UiText {
    common::copy_refused()
}

/// The plate's small words: Copy, or Copied a moment after the code was
/// copied.
pub fn words(copied: bool) -> UiText {
    if copied {
        m::sign_in_code_copied()
    } else {
        m::sign_in_code_copy()
    }
}

/// What the shell said of a code's copy.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Said {
    /// On the clipboard, since this time on a screen's clock.
    Copied(f64),
    Refused,
}

/// What became of the code's last copy, on the shell's word alone: its
/// plate says Copied for [`COPIED_FOR`] seconds once the code is on the
/// clipboard, and [`refusal`] is said under it where the clipboard
/// refused the code, until another press.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Copied {
    copying: Copying,
    said: Option<Said>,
}

impl Copied {
    /// Whether the plate says Copied now.
    pub fn shown(&self) -> bool {
        matches!(self.said, Some(Said::Copied(_)))
    }

    /// Whether [`refusal`] is said now.
    pub fn refused(&self) -> bool {
        self.said == Some(Said::Refused)
    }

    /// The plate pressed: what to ask of the shell for `code`. A refusal
    /// said of the press before goes; Copied stays its moment (the code
    /// is on the clipboard).
    pub fn press(&mut self, code: String) -> UiRequest {
        if self.refused() {
            self.said = None;
        }
        self.copying.ask(code)
    }

    /// A message heard at `now`: whether it was the shell's word on the
    /// last press ([`Copying::answered`]).
    pub fn heard(&mut self, message: &Message, now: f64) -> bool {
        let Some(copied) = self.copying.answered(message) else {
            return false;
        };
        self.said = Some(if copied {
            Said::Copied(now)
        } else {
            Said::Refused
        });
        true
    }

    /// `request` never reached the shell ([`Copying::refused`]): whether
    /// it was the last press's, now refused.
    pub fn never_sent(&mut self, request: &UiRequest) -> bool {
        let own = self.copying.refused(request);
        if own {
            self.said = Some(Said::Refused);
        }
        own
    }

    /// Copied's moment over at `now`: Copy again; whether the words
    /// changed.
    pub fn expire(&mut self, now: f64) -> bool {
        if matches!(self.said, Some(Said::Copied(t)) if now - t >= COPIED_FOR) {
            self.said = None;
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::request::copy_answer;

    fn number(r: &UiRequest) -> Option<u32> {
        match r {
            UiRequest::CopyText(_, n) => *n,
            _ => None,
        }
    }

    /// The plate pressed: its request's number.
    fn press(c: &mut Copied) -> Option<u32> {
        let asked = c.press("K7M-X3Q".into());
        assert!(matches!(&asked, UiRequest::CopyText(t, Some(_)) if t == "K7M-X3Q"));
        number(&asked)
    }

    #[test]
    fn copied_lasts_its_moment_from_the_answer_and_another_begins_it_again() {
        let mut c = Copied::default();
        let first = press(&mut c);
        assert!(!c.shown() && !c.refused(), "not said yet");
        assert!(c.heard(&copy_answer(true, first), 1.0));
        assert!(c.shown());
        let second = press(&mut c);
        assert!(c.shown(), "still on the clipboard");
        assert!(c.heard(&copy_answer(true, second), 2.5));
        assert!(!c.expire(4.4));
        assert!(c.shown());
        assert!(c.expire(4.5));
        assert!(!c.shown() && !c.expire(9.0));
    }

    #[test]
    fn a_refusal_is_said_until_another_press() {
        let mut c = Copied::default();
        let first = press(&mut c);
        let second = press(&mut c);
        assert!(
            !c.heard(&copy_answer(true, first), 1.0),
            "an earlier press's"
        );
        assert!(!c.shown() && !c.refused());
        assert!(c.heard(&copy_answer(false, second), 1.0));
        assert!(c.refused() && !c.shown());
        assert!(!c.expire(60.0) && c.refused());
        let unsent = c.press("K7M-X3Q".into());
        assert!(!c.refused());
        assert!(c.never_sent(&unsent));
        assert!(c.refused() && !c.shown());
    }
}
