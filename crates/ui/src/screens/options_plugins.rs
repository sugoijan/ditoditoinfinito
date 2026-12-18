//! Options → Plugins (plan `source-plugins`, stage 4; desktop
//! only, the module absent from the web's build): a section the desktop
//! shell adds to Options (`World::sections`), at the Advanced level alone
//! (plan `ui-levels`, section 6), made from [`PluginsView`], what
//! the shell read of the plugins folder and its song sources.
//!
//! - **Its lead** says once what a plugin is (a program that runs with
//!   the player's access, which the game cannot check), how one is added
//!   and that the game never fetches one itself.
//! - **The plugins folder**: Open folder (the system's file browser) and
//!   Look again (the folder read again).
//! - **This computer**, the source built into the game: its switch, the
//!   same setting `--sources` writes; its folders are chosen on Find songs.
//! - **Each installed plugin**: one card, with On or Off, its version and
//!   publisher as its folder says, or what keeps it from running now; its
//!   description what it is now; its buttons Enable or Disable (switching
//!   one on asks first, the shell's) and Details, which opens [`dialog`]:
//!   what it is now, its version and publisher, what it does, how far its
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

use ddi_l10n::UiText;
use ddi_l10n::msg::{common, sources as m};

use super::data::{OptionDef, OptionKind, OptionSection};
use super::find_songs::Reach;

/// The section's id (its English name).
pub const SECTION: &str = "Plugins";
/// The plugins folder's row: Open folder, Look again.
pub const FOLDER: &str = "plugins.folder";
/// This computer's switch.
pub const THIS_COMPUTER: &str = "plugins.this-computer";
/// The row saying no plugin is installed.
pub const NONE: &str = "plugins.none";
/// A plugin's card, by its id after the prefix.
pub const PLUGIN: &str = "plugins.plugin.";
/// A plugin's details dialog among the layers.
pub const DETAILS_DIALOG: &str = "plugin-details";
/// A folder that is not a plugin the game takes, by its place in the list.
pub const REFUSED: &str = "plugins.refused.";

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
    /// Keeps the songs it fetches in a folder of its own, which the game
    /// lists (`managed`).
    Keep,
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
        rows.push(plugin_row(p));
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

/// A plugin's card: what it is now, and its buttons, Enable or Disable
/// (none where it cannot run here at all) and Details ([`press`]).
fn plugin_row(p: &PluginView) -> OptionDef {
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
    let note = state.unwrap_or_else(|| {
        let on = if p.on { common::on() } else { common::off() };
        m::plugins_version_by(on, p.version.as_str(), p.publisher.as_str())
    });
    let switch = if p.on {
        m::plugins_disable()
    } else {
        m::plugins_enable()
    };
    let switches = switches(p);
    let mut buttons: Vec<String> = Vec::new();
    if switches {
        buttons.push(switch.into());
    }
    buttons.push(m::plugins_details().into());
    let mut out = row(
        &format!("{PLUGIN}{}", p.id),
        UiText::data(&p.name).into(),
        OptionKind::Actions(buttons),
        0,
        note.into(),
        now(p).into(),
    );
    // Off by default: counted at Basic where it is on, as a switch is.
    if switches {
        out.default = Some(0);
        out.changes = Some(usize::from(p.on));
    }
    out
}

/// Whether a plugin can be switched on or off (one that cannot run with
/// this game cannot).
fn switches(p: &PluginView) -> bool {
    !matches!(p.state, State::Incompatible { .. })
}

/// What a button of a plugin's card does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Press<'a> {
    /// Enable (`true`) or Disable: the shell's, which asks before it
    /// switches one on.
    Switch(&'a PluginView, bool),
    /// Details: [`dialog`].
    Details(&'a PluginView),
}

/// What button `button` of row `id` does, where the row is a plugin's as
/// `view` has it.
pub fn press<'a>(view: &'a PluginsView, id: &str, button: usize) -> Option<Press<'a>> {
    let plugin = plugin_of(id)?;
    let p = view.plugins.iter().find(|p| p.id == plugin)?;
    match (switches(p), button) {
        (true, 0) => Some(Press::Switch(p, !p.on)),
        (true, 1) | (false, 0) => Some(Press::Details(p)),
        _ => None,
    }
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
                Can::Keep => m::plugins_can_keep(),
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

/// A plugin's details over Options (its card's Details): its name, what it
/// is now, its version and publisher as it says, what it does, how far
/// its songs may go, its page and its program's SHA-256 ([`details`]: the
/// digest's label and the digest one paragraph); Close (chosen first),
/// Open its page where it names one, and Copy SHA-256 (the shell copies
/// it: `UiRequest::CopyText`, then the button says Copied).
pub fn dialog(env: super::Env, plugin: PluginView) -> super::dialog::DetailsDialog {
    use super::dialog::{Details, DetailsDialog, Paragraph};
    DetailsDialog::new(env, DETAILS_DIALOG, move || {
        let mut paragraphs: Vec<Paragraph> = details(&plugin)
            .into_iter()
            .map(|(text, color)| Paragraph::new(text, color))
            .collect();
        let n = paragraphs.len();
        for p in paragraphs.iter_mut().skip(n.saturating_sub(2)) {
            p.gap_after = false;
        }
        Details {
            title: UiText::data(&plugin.name).into(),
            paragraphs,
            page: plugin
                .homepage
                .clone()
                .map(|url| (m::plugins_open_page().into(), url)),
            copy: [m::plugins_details_copy().into(), m::plugins_details_copied().into()],
            copy_text: plugin.sha256.clone(),
        }
    })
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

/// A row with its note (the model's row: Advanced, as the levels' table
/// leaves every plugin's).
fn row(
    id: &str,
    label: String,
    kind: OptionKind,
    index: usize,
    note: String,
    description: String,
) -> OptionDef {
    let mut r = super::options_model::row(id, label, kind, index, description);
    r.note = note;
    r
}

/// The plugin a card is of.
pub fn plugin_of(id: &str) -> Option<&str> {
    id.strip_prefix(PLUGIN)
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
            Can::Keep,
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
