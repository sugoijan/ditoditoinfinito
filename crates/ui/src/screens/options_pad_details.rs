//! A controller's Details (round PC): what Settings → Controls leaves off
//! its card since its name is short (`controller_hints::short_name`),
//! opened by its card's Details at the Advanced level alone. Its title the
//! card's name; then the whole description the system gives (data), its
//! vendor and product numbers, where its mapping comes from, how many
//! buttons and axes the shell reads of it, and how its button hints were
//! chosen; Close (chosen first) and Copy, which copies them as text for a
//! report. Nothing here is stored: the bindings stay under the id.

use ddi_engine::ConnectedPad;
use ddi_l10n::UiText;
use ddi_l10n::msg::options as m;

use crate::controller_hints::{Family, MappingFrom, PadFacts, Why};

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

/// A controller's Details over Settings: its card's name, [`lines`]
/// (the description in the text's color, the rest muted), Close and Copy,
/// which copies the name and the lines as text.
pub fn dialog(env: super::Env, details: PadDetails) -> super::dialog::DetailsDialog {
    use super::dialog::{Details, DetailsDialog, Paragraph};
    DetailsDialog::new(env, PAD_DETAILS, move || {
        let lines = lines(&details);
        let mut paragraphs: Vec<Paragraph> = lines
            .iter()
            .enumerate()
            .map(|(i, text)| Paragraph::new(text.clone(), if i == 0 { "Text" } else { "Muted" }))
            .collect();
        if let Some(last) = paragraphs.last_mut() {
            last.gap_after = false;
        }
        let mut text = vec![details.name.to_string()];
        text.extend(lines);
        Details {
            title: details.name.as_str().to_string(),
            paragraphs,
            page: None,
            copy: [m::pad_details_copy().into(), m::pad_details_copied().into()],
            copy_text: text.join("\n"),
        }
    })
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
