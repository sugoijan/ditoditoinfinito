//! Presentation of effective controller bindings: [`Hints`], the value the
//! UI core keeps (plan `controller-input-core`), from the
//! bindings, the pads connected and the input the player last used. No
//! input is dispatched here.
use crate::keycaps::Keycap;
use ddi_engine::{ConnectedPad, ControlBindings, MenuInput, PadUse};
use ddi_l10n::UiText;
use ddi_platform::{DeviceId, RawInput, gamepad::Control};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const CHANGED: &str = "ControllerHintsChanged";
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Style {
    #[default]
    Auto,
    Xbox,
    PlayStation,
    Nintendo,
    Generic,
}
impl Style {
    pub const ALL: [Self; 5] = [
        Self::Auto,
        Self::Xbox,
        Self::PlayStation,
        Self::Nintendo,
        Self::Generic,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::Xbox => "Xbox",
            Self::PlayStation => "PlayStation",
            Self::Nintendo => "Nintendo",
            Self::Generic => "Generic",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    Xbox,
    PlayStation,
    DualSense,
    Nintendo,
    Generic,
}
impl Family {
    pub fn label(self) -> &'static str {
        match self {
            Self::Xbox => "Xbox",
            Self::PlayStation => "PlayStation",
            Self::DualSense => "PlayStation (DualSense)",
            Self::Nintendo => "Nintendo",
            Self::Generic => "Generic",
        }
    }
    pub fn row(self) -> usize {
        match self {
            Self::Xbox => 0,
            Self::PlayStation => 1,
            Self::DualSense => 2,
            Self::Nintendo => 3,
            Self::Generic => 4,
        }
    }
}
/// Conservative browser USB formats: Chrome's Vendor/Product suffix or Firefox's
/// leading hex vendor-product pair. Generic names alone establish no brand.
fn browser_usb(id: &str) -> Option<[u16; 2]> {
    let id = id.to_ascii_lowercase();
    if let (Some((_, v)), Some((_, p))) = (id.split_once("vendor: "), id.split_once("product: ")) {
        return Some([
            u16::from_str_radix(v.get(..4)?, 16).ok()?,
            u16::from_str_radix(p.get(..4)?, 16).ok()?,
        ]);
    }
    let mut parts = id.split('-');
    let (v, p) = (parts.next()?, parts.next()?);
    (v.len() == 4 && p.len() == 4).then(|| {
        Some([
            u16::from_str_radix(v, 16).ok()?,
            u16::from_str_radix(p, 16).ok()?,
        ])
    })?
}
/// How [`detect`] knew a controller's family (a controller's Details
/// says it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// Its USB vendor and product numbers.
    UsbIds,
    /// A Sony or Nintendo controller of a model not known: no family's art.
    UnknownModel,
    /// Its reported name, one family's alone.
    Name,
    /// Nothing that says.
    Unrecognized,
}

pub fn detect(pad: &ConnectedPad) -> (Family, Why) {
    use Family::*;
    if let Some([vendor, product]) = pad.vendor_product.or_else(|| browser_usb(&pad.id)) {
        let family = match (vendor, product) {
            (0x054c, 0x0ce6 | 0x0df2) => Some(DualSense),
            (0x054c, 0x05c4 | 0x09cc | 0x0ba0) => Some(PlayStation),
            (0x057e, 0x2009 | 0x200e) => Some(Nintendo),
            (
                0x045e,
                0x028e | 0x02d1 | 0x02dd | 0x02e0 | 0x02ea | 0x02fd | 0x0b00 | 0x0b05 | 0x0b12
                | 0x0b13 | 0x0b20 | 0x0b22,
            ) => Some(Xbox),
            _ => None,
        };
        if let Some(f) = family {
            return (f, Why::UsbIds);
        }
        // Unsupported Nintendo/Sony models must not inherit another model's art.
        if matches!(vendor, 0x054c | 0x057e) {
            return (Generic, Why::UnknownModel);
        }
    }
    let name = pad.id.to_ascii_lowercase();
    let f = if name.contains("dualsense") {
        DualSense
    } else if name.contains("dualshock 4")
        || name.contains("playstation 4")
        || name.contains("ps4 controller")
    {
        PlayStation
    } else if name.contains("xbox") {
        Xbox
    } else if name.contains("switch pro") || name.contains("joy-con (l+r)") {
        Nintendo
    } else {
        return (Generic, Why::Unrecognized);
    };
    (f, Why::Name)
}

/// A controller's name as people know it (round PC), from what the
/// system says of it, never stored: the product's name without what
/// only a program reads (Firefox's and Safari's leading vendor and
/// product numbers, `054c-0ce6-`; Chrome's and desktop's trailing
/// `(STANDARD GAMEPAD Vendor: 045e Product: 0b13)`, `(XInput STANDARD
/// GAMEPAD)`; Safari's ` Extended Gamepad`; trademark marks), in the
/// case the system wrote it. `None` where nothing is left that names it
/// (Firefox's `xinput`, a name of numbers alone): [`pad_name`] names its
/// kind instead.
pub fn short_name(id: &str) -> Option<String> {
    let mut s = id.trim();
    // Firefox, Safari's HID path: vendor-product-name.
    if let Some((_, name)) = id_prefix(s) {
        s = name.trim();
    }
    // Chrome's and desktop's technical part, at the end (once or twice).
    while s.ends_with(')')
        && let Some(open) = s.rfind('(')
    {
        let inner = s[open + 1..s.len() - 1].to_ascii_lowercase();
        if ["standard gamepad", "vendor", "product", "xinput"]
            .iter()
            .any(|w| inner.contains(w))
        {
            s = s[..open].trim_end();
        } else {
            break;
        }
    }
    // Safari 14's GameController path (WebKit bug 216861) said the
    // device's number after the profile.
    if let Some(at) = s.rfind(" deviceId:")
        && s[at + 10..].trim().bytes().all(|b| b.is_ascii_digit())
    {
        s = s[..at].trim_end();
    }
    // Safari's GameController path names the profile after the product.
    for profile in [" Extended Gamepad", " Micro Gamepad"] {
        if s.len() > profile.len() && s.ends_with(profile) {
            s = s[..s.len() - profile.len()].trim_end();
        }
    }
    let tidy = s
        .replace("(R)", " ")
        .replace("(TM)", " ")
        .replace(['®', '™'], " ");
    let tidy = tidy.split_whitespace().collect::<Vec<_>>().join(" ");
    let names = tidy.chars().any(char::is_alphabetic) && !tidy.eq_ignore_ascii_case("xinput");
    names.then_some(tidy)
}

/// A controller's name to show (round PC): [`short_name`], else its kind
/// as [`detect`] tells it ("Xbox controller", "Controller").
pub fn pad_name(pad: &ConnectedPad) -> UiText {
    use ddi_l10n::msg::options as o;
    match short_name(&pad.id) {
        Some(name) => UiText::data(name),
        // Firefox on Windows names every XInput controller `xinput`:
        // Xbox's kind, or one made to stand for it.
        None if pad.id.trim().eq_ignore_ascii_case("xinput") => o::pad_name_xbox(),
        None => match detect(pad).0 {
            Family::Xbox => o::pad_name_xbox(),
            Family::PlayStation | Family::DualSense => o::pad_name_playstation(),
            Family::Nintendo => o::pad_name_switch(),
            Family::Generic => o::pad_name_generic(),
        },
    }
}

/// The names of `pads` (each a different controller, in the order the
/// screens list them: connected ones by their slots, then saved ones),
/// [`pad_name`]'s, two alike told apart by a number after the first
/// ("Xbox Wireless Controller 2"), numbered in the order of their ids
/// (round R4: in the order listed, so the first unplugged, listed after
/// the connected, renamed both): the same while both are among `pads`,
/// connected or saved, and on every screen given the same controllers
/// ([`with_saved`]).
pub fn pad_names(pads: &[ConnectedPad]) -> Vec<UiText> {
    let names: Vec<UiText> = pads.iter().map(pad_name).collect();
    names
        .iter()
        .zip(pads)
        .map(|(name, pad)| {
            let mut alike: Vec<&str> = names
                .iter()
                .zip(pads)
                .filter(|(n, _)| *n == name)
                .map(|(_, p)| p.id.as_str())
                .collect();
            alike.sort_unstable();
            alike.dedup();
            match alike.iter().position(|id| *id == pad.id) {
                Some(n) if n > 0 => ddi_l10n::msg::options::pad_name_numbered(name.clone(), n + 1),
                _ => name.clone(),
            }
        })
        .collect()
}

/// The controllers a screen names: `connected` (one each), then the saved
/// ones (`saved`, their ids: bound or given a style) not connected, as
/// Settings lists them, so that [`pad_names`] numbers two alike the same
/// on every screen.
pub fn with_saved<'a>(
    connected: &[ConnectedPad],
    saved: impl IntoIterator<Item = &'a str>,
) -> Vec<ConnectedPad> {
    let mut pads: Vec<ConnectedPad> = Vec::new();
    for p in connected {
        if !pads.iter().any(|d| d.id == p.id) {
            pads.push(p.clone());
        }
    }
    for id in saved {
        if !pads.iter().any(|d| d.id == id) {
            pads.push(ConnectedPad {
                id: id.to_string(),
                index: u32::MAX,
                standard: false,
                vendor_product: None,
            });
        }
    }
    pads
}

/// Where a controller's mapping to the standard numbering comes from, as
/// its shell knows it (round PC, a controller's Details).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MappingFrom {
    /// The browser's standard mapping (`Gamepad.mapping == "standard"`).
    Browser,
    /// SDL's community mappings, through gilrs (desktop).
    Sdl,
    /// The system's driver, through gilrs (desktop).
    Driver,
    /// None: its controls are numbered as they come.
    Unmapped,
    /// Not said by the shell.
    #[default]
    Unknown,
}

/// What a shell knows of a controller beyond its id (round PC): where
/// its mapping comes from, and how many buttons and axes it reads of it
/// (`None`: not said). Shown in the controller's Details, never stored.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PadFacts {
    pub mapping: MappingFrom,
    pub buttons: Option<usize>,
    pub axes: Option<usize>,
}

thread_local! {
    /// The facts the shell said of each controller seen this run, by id.
    static FACTS: std::cell::RefCell<BTreeMap<String, PadFacts>> =
        const { std::cell::RefCell::new(BTreeMap::new()) };
}

/// The shell says what it knows of controller `id` as it connects.
pub fn note_facts(id: &str, facts: PadFacts) {
    FACTS.with_borrow_mut(|f| f.insert(id.to_string(), facts));
}

/// What the shell said of controller `id` this run, if anything.
pub fn facts(id: &str) -> Option<PadFacts> {
    FACTS.with_borrow(|f| f.get(id).cloned())
}

/// A controller's vendor and product numbers: the shell's, else read from
/// its id (Chrome's `Vendor: … Product: …`, Firefox's and Safari's
/// leading pair, padded or not).
pub fn usb_ids(pad: &ConnectedPad) -> Option<[u16; 2]> {
    if let Some(ids) = pad.vendor_product.or_else(|| browser_usb(&pad.id)) {
        return Some(ids);
    }
    id_prefix(&pad.id).map(|(ids, _)| ids)
}

/// Firefox's and Safari's HID path's leading `vendor-product-` pair, one
/// to four hex digits each, padded or not, and what follows it, the
/// name: `054c-ce6-DualSense…`. [`browser_usb`] reads only the padded
/// pair, as [`detect`] always has.
fn id_prefix(id: &str) -> Option<([u16; 2], &str)> {
    let hex = |s: &str| {
        ((1..=4).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_hexdigit()))
            .then(|| u16::from_str_radix(s, 16).ok())
            .flatten()
    };
    let (v, rest) = id.trim().split_once('-')?;
    let (p, name) = rest.split_once('-')?;
    Some(([hex(v)?, hex(p)?], name))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Glyph {
    Button(u16),
    Dpad(u8),
    /// A control of a pad without the standard mapping, by its kind,
    /// number and direction (named in words, [`control_name`]).
    Raw(Control),
    /// A binding that is no control's, as stored.
    Unknown(String),
}

/// A control by its kind, number and direction, in words ("button 3",
/// "axis 1 −", "hat 0 up"): a raw pad's, whose legends the game knows
/// not.
pub fn control_name(control: &Control) -> UiText {
    use ddi_l10n::msg::devices as d;
    use ddi_platform::gamepad::HatDir;
    match *control {
        Control::Button(n) => d::button(n.to_string()),
        Control::Axis { index, positive } => {
            d::axis(index.to_string(), if positive { "plus" } else { "minus" })
        }
        Control::Hat { index, dir } => d::hat(
            index.to_string(),
            match dir {
                HatDir::Up => "up",
                HatDir::Right => "right",
                HatDir::Down => "down",
                HatDir::Left => "left",
            },
        ),
    }
}

/// A pad's binding as stored (`button:3`), named by its kind and number
/// ([`control_name`]); one that is no control's as it is stored (data).
pub fn binding_name(control: &str) -> UiText {
    control
        .parse::<Control>()
        .map_or_else(|_| UiText::data(control), |c| control_name(&c))
}

/// Controls' names as a list (a lane's), joined as the language joins
/// one: the first and the rest, the rest joined so in turn. `None` for
/// none.
pub fn control_list(names: impl IntoIterator<Item = UiText>) -> Option<UiText> {
    let names: Vec<UiText> = names.into_iter().collect();
    names
        .into_iter()
        .rev()
        .reduce(|rest, first| ddi_l10n::msg::devices::list(first, rest))
}
/// What a cap is named by: what the controller prints, or words.
enum Naming {
    Printed(String),
    Words(UiText),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cap {
    pub family: Family,
    pub glyph: Glyph,
    pub side: Option<u8>,
}
impl Cap {
    pub fn control(pad: &ConnectedPad, family: Family, control: &str) -> Self {
        let parsed = control.parse::<Control>();
        let glyph = match parsed {
            Ok(Control::Button(n @ 0..=15)) if pad.standard => match n {
                12 => Glyph::Dpad(1),
                13 => Glyph::Dpad(2),
                14 => Glyph::Dpad(4),
                15 => Glyph::Dpad(8),
                _ => Glyph::Button(n),
            },
            Ok(c) => Glyph::Raw(c),
            Err(_) => Glyph::Unknown(control.into()),
        };
        Self {
            family,
            glyph,
            side: None,
        }
    }

    /// The control as the screens name it: its legend as the controller
    /// prints it (`A`, `LB`, `Cross`, an arrow: data), else in words (a
    /// generic pad's face buttons by their places, a raw control by its
    /// number: messages).
    pub fn name(&self) -> UiText {
        match self.naming() {
            Naming::Printed(s) => UiText::data(s),
            Naming::Words(t) => t,
        }
    }

    /// As [`Self::name`], plain: a cap's legend, or the text beside it.
    pub fn label(&self) -> String {
        match self.naming() {
            Naming::Printed(s) => s,
            Naming::Words(t) => t.into(),
        }
    }

    /// Whether the control is a standard pad's (a face, shoulder or
    /// menu button, a D-pad direction), named after its cap; a raw one
    /// is named by its number.
    pub fn standard(&self) -> bool {
        matches!(self.glyph, Glyph::Button(_) | Glyph::Dpad(_))
    }

    /// A raw button's number, which its round cap prints.
    pub fn raw_button(&self) -> Option<u16> {
        match self.glyph {
            Glyph::Raw(Control::Button(n)) => Some(n),
            _ => None,
        }
    }

    /// A raw control drawn as a dot with its name beside the cap (an
    /// axis's or a hat's direction, a binding that is no control's).
    pub fn named_beside(&self) -> bool {
        matches!(&self.glyph, Glyph::Raw(_) | Glyph::Unknown(_)) && self.raw_button().is_none()
    }

    fn naming(&self) -> Naming {
        match &self.glyph {
            Glyph::Raw(c) => Naming::Words(control_name(c)),
            Glyph::Unknown(s) => Naming::Printed(s.clone()),
            Glyph::Dpad(mask) => Naming::Printed(
                [(1, "↑"), (2, "↓"), (4, "←"), (8, "→")]
                    .into_iter()
                    .filter(|(bit, _)| mask & bit != 0)
                    .map(|(_, s)| s)
                    .collect(),
            ),
            Glyph::Button(n) => {
                use ddi_l10n::msg::devices as d;
                // A generic pad's face buttons, by their places.
                if self.family == Family::Generic {
                    match n {
                        0 => return Naming::Words(d::face_south()),
                        1 => return Naming::Words(d::face_east()),
                        2 => return Naming::Words(d::face_west()),
                        3 => return Naming::Words(d::face_north()),
                        _ => {}
                    }
                }
                let labels = match self.family {
                    Family::Xbox => [
                        "A", "B", "X", "Y", "LB", "RB", "LT", "RT", "View", "Menu", "LS", "RS",
                    ],
                    Family::PlayStation | Family::DualSense => [
                        "Cross", "Circle", "Square", "Triangle", "L1", "R1", "L2", "R2", "Share",
                        "Options", "L3", "R3",
                    ],
                    Family::Nintendo => [
                        "B", "A", "Y", "X", "L", "R", "ZL", "ZR", "−", "+", "LS", "RS",
                    ],
                    // The face buttons (words) are named above.
                    Family::Generic => [
                        "", "", "", "", "LB", "RB", "LT", "RT", "SELECT", "START", "LS", "RS",
                    ],
                };
                if self.family == Family::DualSense && *n == 8 {
                    Naming::Printed("Create".into())
                } else {
                    match labels.get(*n as usize) {
                        Some(label) => Naming::Printed(label.to_string()),
                        None => Naming::Words(control_name(&Control::Button(*n))),
                    }
                }
            }
        }
    }
    /// [`SHEET`]'s column and optical size. D-pad masks occupy 12..27; raw
    /// uses 28.
    pub fn art(&self) -> (usize, [f32; 2]) {
        match &self.glyph {
            Glyph::Dpad(mask) => (12 + usize::from(*mask), [35.1, 35.1]),
            Glyph::Button(n @ 0..=3) => (
                *n as usize,
                if self.family == Family::Generic {
                    [35.1, 35.1]
                } else {
                    [22.1, 22.1]
                },
            ),
            Glyph::Button(n @ 4..=5) => (*n as usize, [41.6, 26.0]),
            Glyph::Button(n @ 6..=7) => (
                *n as usize,
                [
                    if self.family == Family::Nintendo {
                        29.9
                    } else {
                        26.0
                    },
                    26.0,
                ],
            ),
            Glyph::Button(n @ 8..=9) if self.family == Family::Generic => {
                (*n as usize, [35.49, 16.9])
            }
            Glyph::Button(n @ 8..=11) => (*n as usize, [26.0, 26.0]),
            _ => (28, [26.0, 26.0]),
        }
    }
}
/// The controllers' art: square cells, 29 along its longer side.
pub const SHEET: &str = "ui/controllers.png";
/// The longest side a hint's cap is drawn at ([`Cap::art`]'s).
pub const LONGEST_CAP: f32 = 41.6;
/// The side [`SHEET`] is asked for at where its cells are drawn at most
/// `cell` long.
pub fn sheet_side(cell: f32) -> f32 {
    29.0 * cell
}
/// The input the hints follow: the keyboard, the controller in `slot`
/// whose identity is `id` (`Gamepad.id`), or a touch screen (a finger or
/// a pen on the menus or the play: a play then shows its touch controls,
/// plan `touch-controls`; a key or a pad hides them again).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Source {
    #[default]
    Keyboard,
    Pad {
        slot: u32,
        id: String,
    },
    Touch,
}

impl Source {
    /// A controller is the source.
    pub fn is_pad(&self) -> bool {
        matches!(self, Source::Pad { .. })
    }

    /// A touch screen is the source.
    pub fn is_touch(&self) -> bool {
        *self == Source::Touch
    }
}

/// What hints are drawn from: the controller bindings and the styles the
/// player chose, the pads connected, and the source the player last used.
/// A plain value: the [`crate::Ui`] keeps one, which screens read through
/// [`crate::Cx::hints`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hints {
    controls: ControlBindings,
    styles: BTreeMap<String, Style>,
    pads: Vec<ConnectedPad>,
    source: Source,
}

impl Hints {
    pub fn new(
        controls: ControlBindings,
        styles: BTreeMap<String, Style>,
        pads: Vec<ConnectedPad>,
        source: Source,
    ) -> Hints {
        Hints {
            controls,
            styles,
            pads,
            source,
        }
    }

    /// The source's pad, while it is connected.
    fn pad(&self) -> Option<&ConnectedPad> {
        let Source::Pad { slot, id } = &self.source else {
            return None;
        };
        self.pads.iter().find(|p| p.index == *slot && p.id == *id)
    }

    /// Hints show a controller's controls: a pad is the source, and it is
    /// connected.
    pub fn active(&self) -> bool {
        self.pad().is_some()
    }

    pub fn source(&self) -> &Source {
        &self.source
    }

    pub fn pads(&self) -> &[ConnectedPad] {
        &self.pads
    }

    pub fn controls(&self) -> &ControlBindings {
        &self.controls
    }

    pub fn styles(&self) -> &BTreeMap<String, Style> {
        &self.styles
    }

    /// The connected pad in `slot` whose identity is `id`.
    pub fn pad_at(&self, slot: u32, id: &str) -> Option<&ConnectedPad> {
        self.pads.iter().find(|p| p.index == slot && p.id == id)
    }

    pub(crate) fn with_controls(
        &self,
        controls: ControlBindings,
        styles: BTreeMap<String, Style>,
    ) -> Hints {
        Hints {
            controls,
            styles,
            ..self.clone()
        }
    }

    pub(crate) fn with_pads(&self, pads: Vec<ConnectedPad>, source: Source) -> Hints {
        Hints {
            pads,
            source,
            ..self.clone()
        }
    }

    pub(crate) fn with_source(&self, source: Source) -> Hints {
        Hints {
            source,
            ..self.clone()
        }
    }

    /// One primary control per requested action, combining only D-pad
    /// directions.
    pub fn actions(&self, actions: &[MenuInput]) -> Vec<Keycap> {
        let Some(p) = self.pad() else {
            return Vec::new();
        };
        let f = family(&self.styles, p);
        let mut caps = Vec::new();
        let mut mask = 0;
        for action in actions {
            if let Some(c) = self
                .controls
                .menu_controls(&p.id, p.standard, *action)
                .first()
            {
                let cap = Cap::control(p, f, c);
                if let Glyph::Dpad(m) = cap.glyph {
                    mask |= m;
                } else if !caps.contains(&Keycap::Controller(cap.clone())) {
                    caps.push(Keycap::Controller(cap));
                }
            }
        }
        if mask != 0 {
            caps.insert(
                0,
                Keycap::Controller(Cap {
                    family: f,
                    glyph: Glyph::Dpad(mask),
                    side: None,
                }),
            );
        }
        caps
    }

    /// A standard controller's triggers (LT, RT), which step Settings'
    /// focused card where no menu action takes them (`Input::Step`); none
    /// for a controller without the standard mapping.
    pub fn triggers(&self) -> Vec<Keycap> {
        let Some(p) = self.pad().filter(|p| p.standard) else {
            return Vec::new();
        };
        let f = family(&self.styles, p);
        use ddi_platform::gamepad::standard::{LT, RT};
        [LT, RT]
            .into_iter()
            .map(|b| format!("button:{b}"))
            .filter(|c| self.controls.menu_control(&p.id, true, c).is_none())
            .map(|c| Keycap::Controller(Cap::control(p, f, &c)))
            .collect()
    }

    /// Prefer Confirm; dedicated Start also activates an ordinary menu
    /// when South was consumed by a saved Back binding. The editor
    /// requests Confirm alone.
    pub fn activate(&self) -> Vec<Keycap> {
        let c = self.actions(&[MenuInput::Confirm]);
        if c.is_empty() {
            self.actions(&[MenuInput::Start])
        } else {
            c
        }
    }

    /// The controller's effective Start binding, which cover controls
    /// actually use, as its button is named (Options' lane cover row
    /// says how it moves the cover).
    pub fn cover_start(&self) -> Option<UiText> {
        let p = self.pad()?;
        let b = self.controls.pad(&p.id, p.standard)?;
        let c = b.start.as_ref()?;
        if b.back.as_ref() == Some(c) {
            return None;
        }
        Some(Cap::control(p, family(&self.styles, p), c).name())
    }

    /// The upcoming play's actual assignment under `controls`, including
    /// split two-controller fields.
    pub fn lanes(
        &self,
        layout: &ddi_chart::Layout,
        controls: &ControlBindings,
    ) -> Option<Vec<Option<Keycap>>> {
        let slot = self.pad()?.index;
        let mut out = vec![None; layout.lane_count()];
        let plan = controls.plan(layout, &self.pads);
        let resolved = controls.resolve(layout, &self.pads);
        let split = plan
            .iter()
            .any(|(p, u)| p.index == slot && matches!(u, PadUse::OnePad { .. }));
        // The active controller wins when several can play the whole field.
        for (p, usage) in plan.iter().filter(|(p, _)| p.index == slot).chain(
            plan.iter()
                .filter(|(p, u)| split && p.index != slot && matches!(u, PadUse::OnePad { .. })),
        ) {
            let pairs: Vec<(usize, &Vec<String>)> = match usage {
                PadUse::Table { table, .. } => table.iter().enumerate().collect(),
                PadUse::OnePad { pad, single } => {
                    layout.lanes_of_pad(*pad).zip(single.iter()).collect()
                }
                PadUse::Unused => Vec::new(),
            };
            let b = controls.pad(&p.id, p.standard);
            for (lane, bindings) in pairs {
                if let Some(target) = out.get_mut(lane)
                    && target.is_none()
                {
                    *target = bindings
                        .iter()
                        .find(|c| {
                            b.as_ref().is_none_or(|b| b.back.as_ref() != Some(c))
                                && resolved.lane_of_slot(
                                    &DeviceId::Gamepad(p.id.clone()),
                                    p.index,
                                    c,
                                ) == Some(lane as u8)
                        })
                        .map(|c| {
                            let mut cap = Cap::control(p, family(&self.styles, p), c);
                            if let PadUse::OnePad { pad, .. } = usage {
                                cap.side = Some(pad + 1);
                            }
                            Keycap::Controller(cap)
                        });
                }
            }
        }
        Some(out)
    }
}

pub fn presentation(p: &ConnectedPad, style: Style) -> Family {
    match style {
        Style::Auto => detect(p).0,
        Style::Xbox => Family::Xbox,
        Style::PlayStation => Family::PlayStation,
        Style::Nintendo => Family::Nintendo,
        Style::Generic => Family::Generic,
    }
}

fn family(styles: &BTreeMap<String, Style>, p: &ConnectedPad) -> Family {
    presentation(p, styles.get(&p.id).copied().unwrap_or_default())
}

/// A hint the play shows, kept for the run: the play's view and the
/// renderer's options hold it as `&'static str` (both `Copy`, the
/// renderer's shared with SkinCraft), so each text is made once, in the
/// language spoken, and kept; a few dozen at most (a standard pad's
/// controls in each style, the restart's keys, a language or two).
fn kept(text: ddi_l10n::UiText) -> &'static str {
    thread_local! {
        static KEPT: std::cell::RefCell<std::collections::HashSet<&'static str>> =
            Default::default();
    }
    KEPT.with_borrow_mut(|kept| {
        if let Some(s) = kept.get(text.as_str()) {
            return *s;
        }
        let s: &'static str = Box::leak(String::from(text).into_boxed_str());
        kept.insert(s);
        s
    })
}

/// Quit is shown after the actual cancel control was pressed (`raw`, among
/// `pads` drawn in `styles`), named as its cap is (a standard pad's
/// control in its style). Unknown/raw identities use a truthful
/// reference to that same control, never guessed Back.
pub fn quit_hint(
    raw: &RawInput,
    pads: &[ConnectedPad],
    styles: &BTreeMap<String, Style>,
) -> &'static str {
    use ddi_l10n::msg::prompt;
    let named = pads
        .iter()
        .find(|p| p.index == raw.slot && raw.device == DeviceId::Gamepad(p.id.clone()))
        .map(|p| Cap::control(p, family(styles, p), &raw.control))
        .filter(Cap::standard)
        .map(|cap| cap.name());
    kept(match named {
        Some(control) => prompt::play_quit(control),
        None => prompt::play_quit_this(),
    })
}

/// The hint while a pad's Back is held in a multiplayer stage with
/// attacks, where a short press of it changes the attack policy and only
/// holding it quits (`ddi_session::play`).
pub fn quit_hold_hint(
    raw: &RawInput,
    pads: &[ConnectedPad],
    styles: &BTreeMap<String, Style>,
) -> &'static str {
    use ddi_l10n::msg::prompt;
    let named = pads
        .iter()
        .find(|p| p.index == raw.slot && raw.device == DeviceId::Gamepad(p.id.clone()))
        .map(|p| Cap::control(p, family(styles, p), &raw.control))
        .filter(Cap::standard)
        .map(|cap| cap.name());
    kept(match named {
        Some(control) => prompt::play_quit_hold(control),
        None => prompt::play_quit_hold_this(),
    })
}

/// The keys that cycle a stage's attack policy during play
/// (`ddi_session::play`, D8 and the maintainer's decision of 2026-11-13):
/// either Shift, by physical code, and Tab, each unless the player's
/// bindings give it to a lane (it then plays the lane). In the order a
/// hint names them.
pub const POLICY_KEYS: [&str; 3] = ["ShiftLeft", "ShiftRight", "Tab"];

/// The key a hint names for cycling the attack policy: the first of
/// [`POLICY_KEYS`] that `bound` (whether a lane has the code) leaves free;
/// none where all three are a lane's.
pub fn policy_key(bound: impl Fn(&str) -> bool) -> Option<&'static str> {
    POLICY_KEYS.into_iter().find(|k| !bound(k))
}

/// A policy key's cap ([`POLICY_KEYS`]): Shift for either Shift, else Tab.
pub fn policy_keycap(code: &str) -> crate::keycaps::KeyboardKey {
    if code.starts_with("Shift") {
        crate::keycaps::KeyboardKey::Shift
    } else {
        crate::keycaps::KeyboardKey::Tab
    }
}

/// The name of pad `id`'s `control` (in `slot`, among `pads` drawn in
/// `styles`) as its cap shows it, where it is a standard pad's: the
/// attack policy's pad control (its Back) named beside the label in play.
pub fn pad_control_name(
    pads: &[ConnectedPad],
    styles: &BTreeMap<String, Style>,
    id: &str,
    control: &str,
) -> Option<&'static str> {
    pads.iter()
        .find(|p| p.id == id)
        .map(|p| Cap::control(p, family(styles, p), control))
        .filter(Cap::standard)
        .map(|cap| kept(cap.name()))
}

/// The hint after the touch screen's quit button was pressed.
pub fn quit_button_hint() -> &'static str {
    kept(ddi_l10n::msg::prompt::play_quit_button())
}

/// The restart's hint, after its key (`R`, `\`, as its cap prints it) was
/// pressed.
pub fn restart_hint(key: &str) -> &'static str {
    kept(ddi_l10n::msg::prompt::play_restart(key))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pad(id: &str, standard: bool) -> ConnectedPad {
        ConnectedPad {
            id: id.into(),
            index: 0,
            standard,
            vendor_product: None,
        }
    }
    #[test]
    fn quit_names_the_control_pressed_in_its_style() {
        let raw = |id: &str, control: &str| RawInput {
            device: DeviceId::Gamepad(id.into()),
            slot: 0,
            control: control.into(),
            pressed: true,
            host_time: ddi_platform::HostTime(0.0),
        };
        let pads = [pad("Xbox Wireless Controller", true)];
        let mut styles = BTreeMap::new();
        assert_eq!(
            quit_hint(&raw("Xbox Wireless Controller", "button:1"), &pads, &styles),
            "hold or press B twice to quit"
        );
        // The player's style over the detected one.
        styles.insert("Xbox Wireless Controller".to_string(), Style::PlayStation);
        assert_eq!(
            quit_hint(&raw("Xbox Wireless Controller", "button:1"), &pads, &styles),
            "hold or press Circle twice to quit"
        );
        // A pad not among those known: that control, unnamed.
        assert_eq!(
            quit_hint(&raw("Other", "button:1"), &pads, &styles),
            "hold or press this control twice to quit"
        );
    }

    #[test]
    fn the_plays_hints_speak_the_language_and_are_made_once() {
        let raw = RawInput {
            device: DeviceId::Gamepad("Xbox Wireless Controller".into()),
            slot: 0,
            control: "button:1".into(),
            pressed: true,
            host_time: ddi_platform::HostTime(0.0),
        };
        let pads = [pad("Xbox Wireless Controller", true)];
        let styles = BTreeMap::new();
        ddi_l10n::set_language("en");
        assert_eq!(quit_button_hint(), "hold or press the quit button twice");
        assert_eq!(restart_hint("\\"), "hold or press \\ twice to restart");
        let first = quit_hint(&raw, &pads, &styles);
        assert!(std::ptr::eq(first, quit_hint(&raw, &pads, &styles)));
        ddi_l10n::set_language("ja");
        assert_eq!(
            quit_hint(&raw, &pads, &styles),
            "Bを長押しまたは2回押しで終了"
        );
        assert_eq!(restart_hint("R"), "Rを長押しまたは2回押しでリスタート");
        // A generic pad's face button by its place, in the language; a
        // raw pad's control unnamed.
        let generic = [
            pad("Wireless Controller", true),
            ConnectedPad {
                index: 1,
                ..pad("Raw adapter", false)
            },
        ];
        let press = |id: &str, slot: u32| RawInput {
            device: DeviceId::Gamepad(id.into()),
            slot,
            ..raw.clone()
        };
        assert_eq!(
            quit_hint(&press("Wireless Controller", 0), &generic, &styles),
            "右ボタンを長押しまたは2回押しで終了"
        );
        assert_eq!(
            quit_hint(&press("Raw adapter", 1), &generic, &styles),
            "このボタンを長押しまたは2回押しで終了"
        );
        ddi_l10n::set_language("en");
        assert_eq!(
            quit_hint(&press("Wireless Controller", 0), &generic, &styles),
            "hold or press East twice to quit"
        );
    }

    #[test]
    fn controls_are_named_in_words_in_the_language() {
        let raw = pad("Raw adapter", false);
        let name = |control: &str| Cap::control(&raw, Family::Xbox, control).label();
        let generic = |n: u16| {
            Cap {
                family: Family::Generic,
                glyph: Glyph::Button(n),
                side: None,
            }
            .label()
        };
        ddi_l10n::set_language("en");
        assert_eq!(name("button:3"), "button 3");
        assert_eq!(name("axis:1-"), "axis 1 −");
        assert_eq!(name("axis:1+"), "axis 1 +");
        assert_eq!(name("hat:0:up"), "hat 0 up");
        assert_eq!(name("hat:0:left"), "hat 0 left");
        // A binding that is no control's, as stored.
        assert_eq!(name("pedal"), "pedal");
        assert_eq!(binding_name("button:1000").as_str(), "button 1000");
        assert_eq!(
            (0..4).map(generic).collect::<Vec<_>>(),
            ["South", "East", "West", "North"]
        );
        // What a generic pad prints, as it prints it.
        assert_eq!(generic(8), "SELECT");
        let list =
            |names: &[&str]| control_list(names.iter().map(|c| binding_name(c))).map(String::from);
        assert_eq!(list(&[]), None);
        assert_eq!(list(&["button:1"]).as_deref(), Some("button 1"));
        assert_eq!(
            list(&["button:1", "axis:0+", "hat:2:down"]).as_deref(),
            Some("button 1, axis 0 +, hat 2 down")
        );
        ddi_l10n::set_language("ja");
        assert_eq!(name("button:3"), "ボタン3");
        assert_eq!(name("axis:1-"), "軸1 −");
        assert_eq!(name("hat:0:up"), "ハット0の上");
        assert_eq!(generic(0), "下ボタン");
        assert_eq!(
            list(&["button:1", "axis:0+"]).as_deref(),
            Some("ボタン1、軸0 +")
        );
        ddi_l10n::set_language("en");
        // The round cap prints a raw button's number; another raw
        // control is a dot with its name beside it.
        let cap = |control: &str| Cap::control(&raw, Family::Xbox, control);
        assert_eq!(cap("button:7").raw_button(), Some(7));
        assert!(!cap("button:7").named_beside());
        assert!(cap("axis:2-").named_beside() && cap("pedal").named_beside());
        let standard = Cap::control(&pad("Xbox", true), Family::Xbox, "button:0");
        assert!(standard.standard() && !standard.named_beside());
        assert_eq!(standard.raw_button(), None);
    }

    #[test]
    fn conservative_detection_and_raw_override() {
        assert_eq!(detect(&pad("Wireless Controller", true)).0, Family::Generic);
        assert_eq!(detect(&pad("Pro Controller", true)).0, Family::Generic);
        assert_eq!(detect(&pad("PS3 Controller", true)).0, Family::Generic);
        assert_eq!(
            detect(&pad("054c-0268-Sony Controller", true)).0,
            Family::Generic
        );
        assert_eq!(
            detect(&pad("054c-0ce6-Wireless Controller", true)).0,
            Family::DualSense
        );
        assert_eq!(
            detect(&pad("Nintendo (Vendor: 057e Product: 2009)", true)).0,
            Family::Nintendo
        );
        assert_eq!(
            detect(&pad("Nintendo (Vendor: 057e Product: 2006)", true)).0,
            Family::Generic
        );
        assert!(matches!(
            Cap::control(&pad("Xbox", false), Family::Xbox, "button:0").glyph,
            Glyph::Raw(_)
        ));
    }
    fn source(p: &ConnectedPad) -> Source {
        Source::Pad {
            slot: p.index,
            id: p.id.clone(),
        }
    }

    #[test]
    fn effective_bindings_precedence_and_disconnect() {
        let p = pad("Xbox", true);
        let mut c = ControlBindings::default();
        let mut b = ddi_engine::PadBindings::standard(&p.id);
        b.back = Some("button:2".into());
        c.pads.push(b);
        let h = Hints::new(c.clone(), BTreeMap::new(), vec![p.clone()], source(&p));
        assert!(h.actions(&[MenuInput::More]).is_empty());
        assert_eq!(h.actions(&[MenuInput::Back])[0].label(), "B");
        let l = h.lanes(&ddi_chart::Layout::dance_single(), &c).unwrap();
        assert_eq!(l[0].as_ref().unwrap().label(), "LB");
        let keys = Hints::new(
            c.clone(),
            BTreeMap::new(),
            vec![p.clone()],
            Source::Keyboard,
        );
        assert!(!keys.active() && keys.actions(&[MenuInput::Back]).is_empty());
        // Its slot taken by another pad: not active.
        let gone = Hints::new(c, BTreeMap::new(), vec![pad("Other", true)], source(&p));
        assert!(!gone.active());
    }

    #[test]
    fn diagrams_use_effective_custom_raw_and_split_tables() {
        let p = pad("Xbox", true);
        let other = ConnectedPad {
            index: 1,
            ..pad("DualSense", true)
        };
        let mut c = ControlBindings::default();
        let mut b = ddi_engine::PadBindings::standard(&p.id);
        b.single[0] = vec!["button:14".into()];
        b.single[1].clear();
        b.single[2] = vec!["button:8".into(), "button:7".into()]; // Back consumes its own control.
        c.pads.push(b);
        let h = Hints::new(
            c.clone(),
            BTreeMap::new(),
            vec![p.clone(), other],
            source(&p),
        );
        let single = h.lanes(&ddi_chart::Layout::dance_single(), &c).unwrap();
        assert_eq!(single[0].as_ref().unwrap().label(), "←");
        assert!(
            single[1].is_none(),
            "another pad must not hide an explicitly unbound lane"
        );
        assert_eq!(single[2].as_ref().unwrap().label(), "RT");
        let double = h
            .lanes(&ddi_chart::Layout::builtin("dance-double").unwrap(), &c)
            .unwrap();
        assert_eq!(double[4].as_ref().unwrap().label(), "L1");
        assert!(matches!(
            &double[4],
            Some(Keycap::Controller(Cap { side: Some(2), .. }))
        ));
        let raw = pad("Raw adapter", false);
        let b = ddi_engine::PadBindings {
            id: raw.id.clone(),
            single: vec![
                vec!["button:40".into()],
                vec!["axis:3-".into()],
                vec!["hat:0:up".into()],
                vec![],
            ],
            ..Default::default()
        };
        let c = ControlBindings {
            pads: vec![b],
            ..Default::default()
        };
        let h = Hints::new(
            c.clone(),
            BTreeMap::from([(raw.id.clone(), Style::Nintendo)]),
            vec![raw.clone()],
            source(&raw),
        );
        let caps = h.lanes(&ddi_chart::Layout::dance_single(), &c).unwrap();
        assert!(caps[..3].iter().all(|c| matches!(
            c,
            Some(Keycap::Controller(Cap {
                glyph: Glyph::Raw(_),
                ..
            }))
        )));
        assert!(caps[3].is_none());
    }

    /// Real `Gamepad.id` strings and gilrs names (round PC), each with the
    /// short name shown. Sources: Chrome's, Firefox's and Safari's forms
    /// from the cross-browser sample list (gist.github.com/Enichan/
    /// de1618d2c481523bd0c1123800bfe747) and WebKit bugs 216861 and
    /// 217664; desktop's from `pads::pad_id` over the names gilrs reported
    /// in this repository's tests. Those marked UNCONFIRMED are the forms
    /// documented, not seen on a current browser here.
    #[test]
    fn a_controllers_short_name_keeps_the_product_and_drops_the_numbers() {
        let cases: &[(&str, Option<&str>)] = &[
            // Chrome (Windows, macOS, Linux).
            (
                "Xbox Wireless Controller (STANDARD GAMEPAD Vendor: 045e Product: 0b13)",
                Some("Xbox Wireless Controller"),
            ),
            (
                "Xbox 360 Controller (XInput STANDARD GAMEPAD)",
                Some("Xbox 360 Controller"),
            ),
            (
                "Wireless Controller (STANDARD GAMEPAD Vendor: 054c Product: 05c4)",
                Some("Wireless Controller"),
            ),
            (
                "DualSense Wireless Controller (STANDARD GAMEPAD Vendor: 054c Product: 0ce6)",
                Some("DualSense Wireless Controller"),
            ),
            (
                "Sony PLAYSTATION(R)3 Controller (STANDARD GAMEPAD Vendor: 054c Product: 0268)",
                Some("Sony PLAYSTATION 3 Controller"),
            ),
            (
                "Pro Controller (Vendor: 057e Product: 2009)",
                Some("Pro Controller"),
            ),
            (
                "8Bitdo SF30 Pro (Vendor: 2dc8 Product: 6000)",
                Some("8Bitdo SF30 Pro"),
            ),
            (
                "Logitech Dual Action (STANDARD GAMEPAD Vendor: 046d Product: c216)",
                Some("Logitech Dual Action"),
            ),
            (
                "USB JOYSTICK PS3 (Vendor: 1f4f Product: 0008)",
                Some("USB JOYSTICK PS3"),
            ),
            // Firefox: vendor-product-name, padded or not; XInput's alone.
            (
                "046d-c216-Logitech Dual Action",
                Some("Logitech Dual Action"),
            ),
            ("054c-0ce6-Wireless Controller", Some("Wireless Controller")),
            ("54c-268-Sony Controller", Some("Sony Controller")),
            ("810-3-USB Gamepad", Some("USB Gamepad")),
            ("xinput", None),
            ("0079-0006-", None),
            // Safari: its HID path as Firefox's; its GameController path
            // the product and the profile (UNCONFIRMED on current Safari).
            (
                "46d-c216-Logicool Dual Action",
                Some("Logicool Dual Action"),
            ),
            (
                "Xbox Wireless Controller Extended Gamepad",
                Some("Xbox Wireless Controller"),
            ),
            (
                "Xbox Wireless Controller Extended Gamepad deviceId: 0",
                Some("Xbox Wireless Controller"),
            ),
            ("Nimbus Extended Gamepad", Some("Nimbus")),
            // Desktop: gilrs' name and the numbers, `pads::pad_id`.
            (
                "Xbox Wireless Controller (Vendor: 045e Product: 0b13)",
                Some("Xbox Wireless Controller"),
            ),
            ("Dance pad (Vendor: 0b43 Product: 0003)", Some("Dance pad")),
            ("Nintendo (Vendor: 057e Product: 2009)", Some("Nintendo")),
            ("  (Vendor: 0000 Product: 0000)", None),
            ("1234 (Vendor: 0001 Product: beef)", None),
            // A name with brackets of its own keeps them; marks go.
            ("Arcade Stick (Rev 2)", Some("Arcade Stick (Rev 2)")),
            ("Pad™  Pro®", Some("Pad Pro")),
        ];
        for (id, want) in cases {
            assert_eq!(short_name(id).as_deref(), *want, "{id}");
        }
}

    #[test]
    fn a_controller_with_no_name_is_named_by_its_kind_and_two_alike_numbered() {
        ddi_l10n::set_language("en");
        let with = |id: &str, vp: Option<[u16; 2]>| ConnectedPad {
            vendor_product: vp,
            ..pad(id, true)
        };
        assert_eq!(pad_name(&with("xinput", None)).as_str(), "Xbox controller");
        assert_eq!(
            pad_name(&with("  (Vendor: 054c Product: 0ce6)", None)).as_str(),
            "PlayStation controller"
        );
        assert_eq!(
            pad_name(&with("057e-2009-", None)).as_str(),
            "Switch controller"
        );
        assert_eq!(pad_name(&with("0079-0006-", None)).as_str(), "Controller");
        let names = pad_names(&[
            with(
                "Xbox Wireless Controller (Vendor: 045e Product: 0b13)",
                None,
            ),
            with("054c-0ce6-DualSense Wireless Controller", None),
            with(
                "Xbox Wireless Controller (Vendor: 045e Product: 0b12)",
                None,
            ),
            with("xinput", None),
            with(
                "Xbox Wireless Controller (Vendor: 045e Product: 02fd)",
                None,
            ),
        ]);
        let names: Vec<&str> = names.iter().map(|n| n.as_str()).collect();
        // Numbered by their ids (round R4): 02fd, 0b12, 0b13.
        assert_eq!(
            names,
            [
                "Xbox Wireless Controller 3",
                "DualSense Wireless Controller",
                "Xbox Wireless Controller 2",
                "Xbox controller",
                "Xbox Wireless Controller",
            ]
        );
    }

    /// Round R4 (F2): two alike are numbered by their ids, not by where
    /// they are listed: the first of them unplugged (its bindings saved,
    /// listed after the connected) keeps its name, and so does the other.
    #[test]
    fn two_alike_keep_their_names_wherever_they_are_listed() {
        ddi_l10n::set_language("en");
        let a = pad("Xbox Wireless Controller (Vendor: 045e Product: 0b12)", true);
        let b = pad("Xbox Wireless Controller (Vendor: 045e Product: 0b13)", true);
        let named = |pads: &[ConnectedPad]| -> Vec<(String, String)> {
            pads.iter()
                .zip(pad_names(pads))
                .map(|(p, n)| (p.id.clone(), n.as_str().to_string()))
                .collect()
        };
        let mut both = named(&[a.clone(), b.clone()]);
        let mut swapped = named(&[b, a]);
        both.sort();
        swapped.sort();
        assert_eq!(both, swapped);
        assert_eq!(both[0].1, "Xbox Wireless Controller");
        assert_eq!(both[1].1, "Xbox Wireless Controller 2");
    }

    #[test]
    fn a_controllers_numbers_come_from_the_shell_or_its_id() {
        let with = |id: &str, vp: Option<[u16; 2]>| ConnectedPad {
            vendor_product: vp,
            ..pad(id, true)
        };
        assert_eq!(
            usb_ids(&with("Pad", Some([0x45e, 0xb13]))),
            Some([0x45e, 0xb13])
        );
        assert_eq!(
            usb_ids(&with(
                "X (STANDARD GAMEPAD Vendor: 054c Product: 0ce6)",
                None
            )),
            Some([0x54c, 0xce6])
        );
        assert_eq!(
            usb_ids(&with("54c-268-Sony Controller", None)),
            Some([0x54c, 0x268])
        );
        assert_eq!(usb_ids(&with("xinput", None)), None);
        assert_eq!(usb_ids(&with("Arcade-Stick-Pro", None)), None);
        // Round S6B: the pair read once for the numbers and the name, hex
        // digits alone (a signed number never was a name's prefix).
        assert_eq!(id_prefix(" 54c-268-Sony Controller"), Some(([0x54c, 0x268], "Sony Controller")));
        assert_eq!(id_prefix("045e-0b13-"), Some(([0x45e, 0xb13], "")));
        assert_eq!(id_prefix("12345-1-Pad"), None);
        assert_eq!(id_prefix("+1-2-Pad"), None);
        assert_eq!(short_name("+1-2-Pad").as_deref(), Some("+1-2-Pad"));
    }
}
