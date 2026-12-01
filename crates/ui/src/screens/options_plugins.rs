//! Options → Plugins (`docs/plans/source-plugins.md`, stage 4; desktop
//! only, the module absent from the web's build): a section the desktop
//! shell adds to Options (`World::sections`), at the Advanced level alone
//! (`docs/plans/ui-levels.md`, section 6), made from [`PluginsView`], what
//! the shell read of the plugins folder and its song sources.
//!
//! - **Its lead** says once what a plugin is (a program that runs with
//!   the player's access, which the game cannot check), how one is added
//!   and that the game never fetches one itself.
//! - **The plugins folder**: Open folder (the system's file browser) and
//!   Look again (the folder read again).
//! - **This computer**, the source built into the game: its switch, the
//!   same setting `--sources` writes; its folders are chosen on Find songs.
//! - **Each installed plugin**: its switch (switching one on asks first,
//!   the shell's), beside it its version, publisher and digest as its
//!   folder says or what keeps it from running now, its description what
//!   it is now; under it a row whose Details opens [`PluginDialog`]: what
//!   it is now, its version and publisher, what it does, how far its
//!   songs may go, its page (Open its page) and its program's whole
//!   SHA-256 (Copy). A folder that is no plugin the game takes says why.
//!
//! Every description is as short as any other row's, so that Options'
//! description panel, sized for the longest sentence on the screen, keeps
//! its height in every section when plugins are installed.
//!
//! Every switch is Off by default: at Basic the section shows only its
//! count of switches on (the levels' rule that nothing set acts unseen).
//! Nothing here starts a plugin: what it does is read from its manifest.
//! Every text is a message or data: a plugin's name, version, publisher,
//! page and hosts, a folder's name and paths are data.

use ddi_actor::Actor;
use ddi_l10n::UiText;
use ddi_l10n::msg::{common, sources as m};

use super::data::{OptionDef, OptionKind, OptionSection};
use super::find_songs::Reach;
use crate::nav::Focusable;
use crate::screen::{Cx, Handled, Input, Screen};
use crate::state::settings::Level;

/// The section's id (its English name).
pub const SECTION: &str = "Plugins";
/// The plugins folder's row: Open folder, Look again.
pub const FOLDER: &str = "plugins.folder";
/// This computer's switch.
pub const THIS_COMPUTER: &str = "plugins.this-computer";
/// The row saying no plugin is installed.
pub const NONE: &str = "plugins.none";
/// A plugin's switch, by its id after the prefix.
pub const PLUGIN: &str = "plugins.plugin.";
/// A plugin's Details row, by its id after the prefix.
pub const DETAILS: &str = "plugins.details.";
/// A plugin's details dialog among the layers.
pub const DETAILS_DIALOG: &str = "plugin-details";
/// A folder that is not a plugin the game takes, by its place in the list.
pub const REFUSED: &str = "plugins.refused.";

/// How many characters of a program's SHA-256 its row shows (the whole in
/// its details).
pub const SHORT_SHA: usize = 12;

/// The most characters of what the shell read that a refused folder's
/// description shows (the reader's words, a path), so that it stays a
/// sentence of a line or two.
pub const SHORT_WHY: usize = 100;

/// What the section shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PluginsView {
    /// The plugins folder's path (data), where there is one.
    pub folder: String,
    /// The folder is being read (the page opened, Look again).
    pub looking: bool,
    /// This computer is on, and the folders it searches (data).
    pub this_computer: bool,
    pub folders: Vec<String>,
    pub plugins: Vec<PluginView>,
    pub refused: Vec<RefusedView>,
}

/// An installed plugin, as its folder says.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PluginView {
    pub id: String,
    /// Its name in the player's language (else English), its version and
    /// publisher, as its manifest says (data, cleaned).
    pub name: String,
    pub version: String,
    pub publisher: String,
    /// Its page, where its manifest names one (an http or https link).
    pub homepage: Option<String>,
    /// What it does, from its manifest.
    pub can: Vec<Can>,
    /// The sites and paths it claims links of (data).
    pub links: Vec<String>,
    /// How far its songs may go.
    pub reach: Reach,
    /// Its program's SHA-256, in lowercase hex.
    pub sha256: String,
    /// Switched on.
    pub on: bool,
    pub state: State,
}

/// What a plugin does, as its manifest declares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Can {
    Search,
    Filters,
    Browse,
    Describe,
    Fetch,
    /// What the player may give it.
    Folder,
    Url,
    Link,
    Text,
}

/// What a plugin is now, beyond its switch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    /// Nothing keeps it from running.
    #[default]
    Ready,
    /// It ended badly three times this run: off until the game starts
    /// again.
    StoppedWorking,
    /// It did not start as its manifest says (its Hello): off for the run.
    NotAsDeclared,
    /// Its program is not the one hashed when the plugins folder was read
    /// (replaced since): not run until Look again reads the folder.
    ProgramChanged,
    /// It speaks no protocol version the game speaks (from its manifest,
    /// or its Hello): it cannot run here.
    Incompatible { plugin_newer: bool },
    /// It was off for the run, and Look again found its program replaced
    /// (another SHA-256): a fresh start, said until the folder is read
    /// again.
    FreshStart,
}

/// A folder in the plugins folder that is no plugin the game takes.
#[derive(Clone, Debug, PartialEq)]
pub struct RefusedView {
    /// Its folder's name (data).
    pub folder: String,
    pub why: Refusal,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Refusal {
    /// No `plugin.toml` it can read.
    NoManifest,
    /// Its `plugin.toml` does not read: why, in the reader's words (data).
    Manifest(String),
    /// Its folder is not named as its manifest says.
    NotItsFolder,
    /// No program for this computer: this computer's kind and where it was
    /// looked for (data).
    NoProgram { platform: String, path: String },
}

/// The section, every row Advanced.
pub fn section(view: &PluginsView) -> OptionSection {
    let mut rows = Vec::new();
    let note: UiText = if view.looking {
        m::plugins_folder_looking()
    } else if view.plugins.is_empty() {
        m::plugins_folder_none()
    } else {
        m::plugins_folder_count(view.plugins.len())
    };
    rows.push(row(
        FOLDER,
        m::plugins_folder().into(),
        OptionKind::Actions(vec![
            m::plugins_open_folder().into(),
            m::plugins_look_again().into(),
        ]),
        0,
        note.into(),
        m::plugins_folder_description(view.folder.as_str()).into(),
    ));
    // Its folders beside its switch (cut where long), counted in its
    // sentence.
    let mut this_computer = switch(
        THIS_COMPUTER,
        m::this_computer().into(),
        view.this_computer,
        UiText::data(view.folders.join(" · ")).into(),
        if view.folders.is_empty() {
            m::plugins_this_computer_description()
        } else {
            m::plugins_this_computer_folders(view.folders.len())
        }
        .into(),
    );
    this_computer.heading = Some(m::plugins_built_in_heading().into());
    rows.push(this_computer);
    let first = rows.len();
    if view.plugins.is_empty() && view.refused.is_empty() && !view.looking {
        rows.push(row(
            NONE,
            String::new(),
            OptionKind::Actions(Vec::new()),
            0,
            m::plugins_none().into(),
            m::plugins_none_description().into(),
        ));
    }
    for p in &view.plugins {
        rows.extend(plugin_rows(p));
    }
    for (i, r) in view.refused.iter().enumerate() {
        rows.push(refused_row(i, r));
    }
    if let Some(r) = rows.get_mut(first) {
        r.heading = Some(m::plugins_installed_heading().into());
    }
    OptionSection {
        id: SECTION.into(),
        name: m::plugins_section().into(),
        options: rows,
        lead: m::plugins_lead().into(),
        ..OptionSection::default()
    }
}

/// A plugin's switch (or, where it cannot run here at all, its row
/// saying why) and its Details row.
fn plugin_rows(p: &PluginView) -> Vec<OptionDef> {
    let name: String = UiText::data(&p.name).into();
    let state: Option<UiText> = match p.state {
        State::Ready => None,
        State::StoppedWorking => Some(m::plugins_state_stopped()),
        State::NotAsDeclared => Some(m::plugins_state_not_as_declared()),
        State::ProgramChanged => Some(m::plugins_state_program_changed()),
        State::Incompatible { plugin_newer: true } => Some(m::plugins_state_newer()),
        State::Incompatible {
            plugin_newer: false,
        } => Some(m::plugins_state_older()),
        State::FreshStart => Some(m::plugins_state_fresh()),
    };
    let note: String = state
        .unwrap_or_else(|| {
            let short: String = p.sha256.chars().take(SHORT_SHA).collect();
            m::plugins_version_by(p.version.as_str(), p.publisher.as_str(), short)
        })
        .into();
    let mut out = Vec::new();
    let id = format!("{PLUGIN}{}", p.id);
    let description: String = now(p).into();
    if matches!(p.state, State::Incompatible { .. }) {
        // Nothing to switch: it cannot run with this game.
        out.push(row(
            &id,
            name,
            OptionKind::Actions(Vec::new()),
            0,
            note,
            description,
        ));
    } else {
        out.push(switch(&id, name, p.on, note, description));
    }
    // Its label the plugin's name, the description panel's title while
    // the row is focused (the row under the switch says Details).
    out.push(row(
        &format!("{DETAILS}{}", p.id),
        UiText::data(&p.name).into(),
        OptionKind::Actions(vec![m::plugins_details().into()]),
        0,
        String::new(),
        m::plugins_details_description(UiText::data(&p.name)).into(),
    ));
    out
}

/// What a plugin is now, a sentence.
fn now(p: &PluginView) -> UiText {
    match (p.state, p.on) {
        (State::Ready, false) => m::plugins_now_off(),
        (State::Ready, true) => m::plugins_now_on(),
        (State::FreshStart, on) => m::plugins_now_fresh(if on {
            m::plugins_now_on()
        } else {
            m::plugins_now_off()
        }),
        (State::StoppedWorking, _) => m::plugins_now_stopped(),
        (State::NotAsDeclared, _) => m::plugins_now_not_as_declared(),
        (State::ProgramChanged, _) => m::plugins_now_program_changed(),
        (State::Incompatible { plugin_newer: true }, _) => m::plugins_now_newer(),
        (
            State::Incompatible {
                plugin_newer: false,
            },
            _,
        ) => m::plugins_now_older(),
    }
}

/// A plugin's details, paragraph by paragraph with the color each is
/// drawn in: what it is now, its version and publisher, what it does, how
/// far its songs may go, its page, and its program's SHA-256 (in groups
/// of eight).
pub fn details(p: &PluginView) -> Vec<(String, &'static str)> {
    let can: Vec<String> = p
        .can
        .iter()
        .map(|c| {
            String::from(match c {
                Can::Search => m::plugins_can_search(),
                Can::Filters => m::plugins_can_filters(),
                Can::Browse => m::plugins_can_browse(),
                Can::Describe => m::plugins_can_describe(),
                Can::Fetch => m::plugins_can_fetch(),
                Can::Folder => m::plugins_can_folder(),
                Can::Url => m::plugins_can_url(),
                Can::Text => m::plugins_can_text(),
                Can::Link => m::plugins_can_link(UiText::data(p.links.join(", "))),
            })
        })
        .collect();
    let reach = match p.reach {
        Reach::Play => m::plugins_reach_play(),
        Reach::Rooms => m::plugins_reach_rooms(),
        Reach::Keep => m::plugins_reach_keep(),
    };
    let page = match &p.homepage {
        Some(h) => m::plugins_page(h.as_str()),
        None => m::plugins_no_page(),
    };
    let grouped: Vec<String> = p
        .sha256
        .as_bytes()
        .chunks(8)
        .map(|c| String::from_utf8_lossy(c).into_owned())
        .collect();
    vec![
        (now(p).into(), "Text"),
        (
            m::plugins_details_version(p.version.as_str(), p.publisher.as_str()).into(),
            "Muted",
        ),
        (m::plugins_details_can(can.join(" · ")).into(), "Muted"),
        (reach.into(), "Muted"),
        (page.into(), "Muted"),
        (m::plugins_details_sha().into(), "Muted"),
        (UiText::data(grouped.join(" ")).into(), "Text"),
    ]
}

/// The plugin a row of the section is of, where `id` is a Details row
/// (the dialog to open, as the shell knows it now).
pub fn details_of<'a>(view: &'a PluginsView, id: &str) -> Option<&'a PluginView> {
    let plugin = id.strip_prefix(DETAILS)?;
    view.plugins.iter().find(|p| p.id == plugin)
}

/// The shell's part of a Details row's press: the dialog over Options,
/// where `id` is one of `view`'s; whether it opened.
pub fn open_details(env: &super::Env, view: &PluginsView, id: &str, cx: &mut Cx) -> bool {
    let Some(p) = details_of(view, id) else {
        return false;
    };
    cx.overlay(PluginDialog::new(env.clone(), p.clone()), true);
    true
}

/// A plugin's details over Options (its Details row): its name, what it
/// is now, its version and publisher as it says, what it does, how far
/// its songs may go, its page and its program's SHA-256; Close (chosen
/// first), Open its page where it names one, and Copy SHA-256 (the
/// shell copies it: `UiRequest::CopyText`, then the button says Copied).
pub struct PluginDialog {
    env: super::Env,
    plugin: PluginView,
    copied: bool,
}

impl PluginDialog {
    pub fn new(env: super::Env, plugin: PluginView) -> PluginDialog {
        PluginDialog {
            env,
            plugin,
            copied: false,
        }
    }

    fn buttons(&self) -> Vec<(&'static str, String, &'static str)> {
        let mut b = vec![("Close", common::close().into(), "Button")];
        if self.plugin.homepage.is_some() {
            b.push(("Page", m::plugins_open_page().into(), "Button"));
        }
        let copy = if self.copied {
            m::plugins_details_copied()
        } else {
            m::plugins_details_copy()
        };
        b.push(("Copy", copy.into(), "Button"));
        b
    }
}

impl Screen for PluginDialog {
    fn presentation(&self) -> Option<crate::look::Presentation<'_>> {
        Some(self.env.presentation())
    }

    fn name(&self) -> &str {
        DETAILS_DIALOG
    }

    fn build(&mut self, cx: &mut Cx) -> Actor {
        use super::dialog::{button_rows, fitted_dialog, shell, wrap_lines};
        let vp = cx.viewport().screen;
        let (screen, scale) = super::narrow_fit(&self.env, vp);
        let env = self.env.clone();
        let w = 580.0_f32.min(screen[0] - 32.0);
        let (line, gap) = (18.0, 8.0);
        let paragraphs: Vec<(Vec<String>, &'static str)> = details(&self.plugin)
            .into_iter()
            .map(|(text, color)| (wrap_lines(&text, w - 48.0, 14.0), color))
            .collect();
        let lines: usize = paragraphs.iter().map(|(l, _)| l.len()).sum();
        // The digest's label and the digest read as one paragraph.
        let gaps = paragraphs.len().saturating_sub(2);
        let body = lines as f32 * line + gaps as f32 * gap;
        let h = 160.0 + body;
        let title: String = UiText::data(&self.plugin.name).into();
        let (mut c, [x, y]) = shell(&env, screen, [w, h], &title);
        let mut at = y + 66.0;
        let mut i = 0;
        for (n, (wrapped, color)) in paragraphs.iter().enumerate() {
            for l in wrapped {
                let mut t = env.text(&format!("Body{i}"), l, 14.0, 400, color);
                crate::look::ellipsized(&mut t, w - 48.0);
                c.push(super::left(t, x + 24.0, at));
                at += line;
                i += 1;
            }
            if n + 2 < paragraphs.len() {
                at += gap;
            }
        }
        let buttons = self.buttons();
        let per_row = buttons.len();
        c.extend(button_rows(&env, &buttons, per_row, [x, y, w, h], 180.0));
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
                    "Page" => {
                        if let Some(url) = &self.plugin.homepage {
                            cx.request(crate::UiRequest::OpenUrl(url.clone()));
                        }
                    }
                    "Copy" => {
                        cx.request(crate::UiRequest::CopyText(self.plugin.sha256.clone()));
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

/// `text` on one line (its runs of spaces and line breaks one space), at
/// most `max` characters, cut with "…" where longer.
fn one_line(text: &str, max: usize) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= max {
        return flat;
    }
    let mut cut: String = flat.chars().take(max.saturating_sub(1)).collect();
    cut.push('…');
    cut
}

fn refused_row(i: usize, r: &RefusedView) -> OptionDef {
    let (note, description) = match &r.why {
        Refusal::NoManifest => (
            m::plugins_refused_no_manifest(),
            m::plugins_refused_no_manifest_description(),
        ),
        Refusal::Manifest(why) => (
            m::plugins_refused_manifest(),
            m::plugins_refused_manifest_description(one_line(why, SHORT_WHY)),
        ),
        Refusal::NotItsFolder => (
            m::plugins_refused_folder(),
            m::plugins_refused_folder_description(),
        ),
        Refusal::NoProgram { platform, path } => (
            m::plugins_refused_program(),
            m::plugins_refused_program_description(platform.as_str(), one_line(path, SHORT_WHY)),
        ),
    };
    row(
        &format!("{REFUSED}{i}"),
        UiText::data(&r.folder).into(),
        OptionKind::Actions(Vec::new()),
        0,
        note.into(),
        description.into(),
    )
}

/// A switch, Off by default: counted at Basic where it is on.
fn switch(id: &str, label: String, on: bool, note: String, description: String) -> OptionDef {
    let mut r = row(
        id,
        label,
        OptionKind::Choices(vec![common::off().into(), common::on().into()]),
        usize::from(on),
        note,
        description,
    );
    r.default = Some(0);
    r
}

fn row(
    id: &str,
    label: String,
    kind: OptionKind,
    index: usize,
    note: String,
    description: String,
) -> OptionDef {
    OptionDef {
        id: id.into(),
        label,
        kind,
        index,
        note,
        description,
        heading: None,
        level: Level::Advanced,
        default: None,
        changes: None,
        group: String::new(),
        lead: String::new(),
        also: None,
        locked: false,
    }
}

/// The plugin a switch's or a Details row is of.
pub fn plugin_of(id: &str) -> Option<&str> {
    id.strip_prefix(PLUGIN).or_else(|| id.strip_prefix(DETAILS))
}

/// A section in every state a row can be in (the tests' and the
/// `qps-ploc` walk's).
#[cfg(test)]
pub(crate) fn sample_view() -> PluginsView {
    let plugin = |id: &str, on: bool, state: State| PluginView {
        id: id.into(),
        name: format!("Test {id}"),
        version: "1.0.0".into(),
        publisher: "Tests".into(),
        homepage: Some(format!("https://example.org/{id}")),
        can: vec![
            Can::Search,
            Can::Filters,
            Can::Browse,
            Can::Describe,
            Can::Fetch,
            Can::Folder,
            Can::Url,
            Can::Link,
            Can::Text,
        ],
        links: vec!["example.org/songs".into()],
        reach: Reach::Rooms,
        sha256: "ab".repeat(32),
        on,
        state,
    };
    let mut other = plugin("plain", true, State::Ready);
    other.homepage = None;
    other.reach = Reach::Play;
    PluginsView {
        folder: "/home/plugins".into(),
        looking: false,
        this_computer: true,
        folders: vec!["/a".into(), "/b".into()],
        plugins: vec![
            plugin("good", false, State::Ready),
            other,
            plugin("tired", true, State::StoppedWorking),
            plugin("liar", true, State::NotAsDeclared),
            plugin("swapped", true, State::ProgramChanged),
            plugin("renewed", true, State::FreshStart),
            plugin("future", false, State::Incompatible { plugin_newer: true }),
            plugin(
                "past",
                false,
                State::Incompatible {
                    plugin_newer: false,
                },
            ),
        ],
        refused: vec![
            RefusedView {
                folder: "broken".into(),
                why: Refusal::Manifest("expected `=`".into()),
            },
            RefusedView {
                folder: "empty".into(),
                why: Refusal::NoManifest,
            },
            RefusedView {
                folder: "misnamed".into(),
                why: Refusal::NotItsFolder,
            },
            RefusedView {
                folder: "elsewhere".into(),
                why: Refusal::NoProgram {
                    platform: "aarch64-macos".into(),
                    path: "/home/plugins/elsewhere/bin/aarch64-macos/x".into(),
                },
            },
        ],
    }
}

#[cfg(test)]
#[path = "options_plugins_tests.rs"]
mod tests;
