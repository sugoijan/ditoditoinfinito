//! A controller's Details (round PC): what Settings → Controls leaves off
//! its card since its name is short (`controller_hints::short_name`),
//! opened by its card's Details at the Advanced level alone. Its title the
//! card's name; then the whole description the system gives (data), its
//! vendor and product numbers, where its mapping comes from, how many
//! buttons and axes the shell reads of it, and how its button hints were
//! chosen; Close (chosen first) and Copy, which copies them as text for a
//! report. Nothing here is stored: the bindings stay under the id.

use ddi_actor::Actor;
use ddi_engine::ConnectedPad;
use ddi_l10n::UiText;
use ddi_l10n::msg::{common, options as m};

use crate::controller_hints::{Family, MappingFrom, PadFacts, Why};
use crate::nav::Focusable;
use crate::screen::{Cx, Handled, Input, Screen};

/// The dialog's name among the layers.
pub const PAD_DETAILS: &str = "options-pad-details";

/// What a controller's Details shows.
#[derive(Clone, Debug, PartialEq)]
pub struct PadDetails {
    /// The name its card gives it.
    pub name: UiText,
    /// The controller as the shell knows it (a saved one's placeholder
    /// where it is not connected).
    pub pad: ConnectedPad,
    /// How many of it are connected now.
    pub connected: usize,
    /// What the shell said of it this run.
    pub facts: Option<PadFacts>,
}

/// The Details' lines, each a paragraph: the description, the numbers,
/// the mapping, the controls, the hints.
pub fn lines(d: &PadDetails) -> Vec<String> {
    let mut out = vec![m::pad_details_description(UiText::data(&d.pad.id)).into()];
    out.push(match crate::controller_hints::usb_ids(&d.pad) {
        Some([v, p]) => m::pad_details_ids(format!("{v:04X}"), format!("{p:04X}")).into(),
        None => m::pad_details_no_ids().into(),
    });
    let facts = d.facts.clone().unwrap_or_default();
    let mapping = match (facts.mapping, d.pad.standard) {
        (MappingFrom::Browser, _) => m::pad_details_mapping_browser(),
        (MappingFrom::Sdl, _) => m::pad_details_mapping_sdl(),
        (MappingFrom::Driver, _) => m::pad_details_mapping_driver(),
        (MappingFrom::Unmapped, _) | (MappingFrom::Unknown, false) => m::pad_details_mapping_none(),
        (MappingFrom::Unknown, true) => m::pad_details_mapping_standard(),
    };
    out.push(mapping.into());
    out.push(match (facts.buttons, facts.axes) {
        (Some(b), Some(a)) => m::pad_details_controls(b, a).into(),
        _ => m::pad_details_no_controls().into(),
    });
    let (family, why) = crate::controller_hints::detect(&d.pad);
    let family = UiText::data(match family {
        Family::Generic => String::from(m::pad_style_generic()),
        f => f.label().to_string(),
    });
    out.push(
        match why {
            Why::UsbIds => m::pad_details_hints_ids(family),
            Why::Name => m::pad_details_hints_name(family),
            Why::UnknownModel | Why::Unrecognized => m::pad_details_hints_unknown(family),
        }
        .into(),
    );
    out.push(m::pad_details_connected(d.connected).into());
    out
}

/// A controller's Details over Settings.
pub struct PadDialog {
    env: super::Env,
    details: PadDetails,
    copied: bool,
}

impl PadDialog {
    pub fn new(env: super::Env, details: PadDetails) -> PadDialog {
        PadDialog {
            env,
            details,
            copied: false,
        }
    }

    fn buttons(&self) -> Vec<(&'static str, String, &'static str)> {
        let copy = if self.copied {
            m::pad_details_copied()
        } else {
            m::pad_details_copy()
        };
        vec![
            ("Close", common::close().into(), "Button"),
            ("Copy", copy.into(), "Button"),
        ]
    }
}

impl Screen for PadDialog {
    fn presentation(&self) -> Option<crate::look::Presentation<'_>> {
        Some(self.env.presentation())
    }

    fn name(&self) -> &str {
        PAD_DETAILS
    }

    fn build(&mut self, cx: &mut Cx) -> Actor {
        use super::dialog::{button_rows, fitted_dialog, shell, wrap_lines};
        let vp = cx.viewport().screen;
        let (screen, scale) = super::narrow_fit(&self.env, vp);
        let env = self.env.clone();
        let w = 580.0_f32.min(screen[0] - 32.0);
        let (line, gap) = (18.0, 8.0);
        let paragraphs: Vec<(Vec<String>, &'static str)> = lines(&self.details)
            .into_iter()
            .enumerate()
            .map(|(i, text)| {
                (
                    wrap_lines(&text, w - 48.0, 14.0),
                    if i == 0 { "Text" } else { "Muted" },
                )
            })
            .collect();
        let count: usize = paragraphs.iter().map(|(l, _)| l.len()).sum();
        let body = count as f32 * line + paragraphs.len().saturating_sub(1) as f32 * gap;
        let h = 160.0 + body;
        let (mut c, [x, y]) = shell(&env, screen, [w, h], self.details.name.as_str());
        let mut at = y + 66.0;
        let mut i = 0;
        for (wrapped, color) in &paragraphs {
            for l in wrapped {
                let mut t = env.text(&format!("Body{i}"), l, 14.0, 400, color);
                crate::look::ellipsized(&mut t, w - 48.0);
                c.push(super::left(t, x + 24.0, at));
                at += line;
                i += 1;
            }
            at += gap;
        }
        let buttons = self.buttons();
        c.extend(button_rows(
            &env,
            &buttons,
            buttons.len(),
            [x, y, w, h],
            180.0,
        ));
        self.env.state.borrow_mut().page_items =
            buttons.iter().map(|(n, _, _)| n.to_string()).collect();
        fitted_dialog(c, screen, h, scale)
    }

    fn focusables(&self) -> Vec<Focusable> {
        // Close first: what a press of Start alone does here.
        self.buttons()
            .into_iter()
            .map(|(n, _, _)| Focusable::new(n))
            .collect()
    }

    fn input(&mut self, input: &Input, root: &mut Actor, cx: &mut Cx) -> Handled {
        match input {
            Input::Activate { name } => {
                match name.as_str() {
                    "Close" => cx.close(true),
                    "Copy" => {
                        let mut text = vec![self.details.name.to_string()];
                        text.extend(lines(&self.details));
                        cx.request(crate::UiRequest::CopyText(text.join("\n")));
                        self.copied = true;
                        *root = self.build(cx);
                        root.finish_tweening();
                        cx.focus("Copy");
                    }
                    _ => return Handled::No,
                }
                Handled::Yes
            }
            Input::Outside => {
                cx.close(true);
                Handled::Yes
            }
            _ => Handled::No,
        }
    }
}

/// Round S6B: the Details' hints line says how the family was known, by
/// its numbers, its name, or neither (an unknown model of a known maker
/// too), as before the reason was an enum.
#[cfg(test)]
#[test]
fn the_hints_line_says_how_the_family_was_known() {
    ddi_l10n::set_language("en");
    let hints = |id: &str| {
        let d = PadDetails {
            name: UiText::data(id),
            pad: ConnectedPad {
                id: id.into(),
                index: 0,
                standard: true,
                vendor_product: None,
            },
            connected: 1,
            facts: None,
        };
        lines(&d)[4].clone()
    };
    let got = [
        hints("Xbox Wireless Controller (STANDARD GAMEPAD Vendor: 045e Product: 0b13)"),
        hints("Wireless DualShock 4 pad"),
        hints("054c-0268-PLAYSTATION(R)3 Controller"),
        hints("Generic USB Joystick"),
    ];
    let want = [
        String::from(m::pad_details_hints_ids(UiText::data(Family::Xbox.label()))),
        String::from(m::pad_details_hints_name(UiText::data(Family::PlayStation.label()))),
        String::from(m::pad_details_hints_unknown(UiText::data(String::from(m::pad_style_generic())))),
        String::from(m::pad_details_hints_unknown(UiText::data(String::from(m::pad_style_generic())))),
    ];
    assert_eq!(got, want);
}
