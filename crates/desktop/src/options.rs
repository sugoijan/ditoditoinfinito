//! Options on desktop (plan `desktop`, 7.4): the theme's options
//! screen on the player's settings (`storage.json`), through the shared
//! shell (`ddi_ui::screens::options_shell`), as the web's options page
//! runs it. What only the platform does is [`Desktop`]'s: the volume
//! sample and the chosen announcer's sample line on the preview player
//! (the announcers listed from the song folders on a thread,
//! `crate::library::announcers`), the controllers connected and what they
//! hold (for the bind flow), the settings as edited (the field preview,
//! the menus' bindings), leaving for the songs; with the library on disk,
//! its song folders (added through the system's picker, taken off the
//! list, read again) and the history's export to a file.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::Arc;

use ddi_engine::ConnectedPad;
use ddi_ui::message::Message;
use ddi_ui::screens::options::{OPTIONS_CHANGED, OptionsFeed, OptionsScreen};
use ddi_ui::screens::options_model::{OptionsModel, Reset, World};
use ddi_ui::screens::options_shell::{self, Leave, OptionsPlatform, SharesFeed};
use ddi_ui::screens::{Env, sample};
use ddi_ui::state::settings::Settings;
use ddi_ui::{Cx, Ui};

use crate::library::announcers::DiskAnnouncer;
use crate::preview::SharedPlayer;
use crate::sources::plugins;
use ddi_ui::screens::options::OptionsCall;
use ddi_ui::screens::options_plugins as section;

/// What the options screen and the shell share.
pub struct Shared {
    pub model: Rc<RefCell<OptionsModel>>,
    pub feed: OptionsFeed,
    /// The controls each controller (by id) holds now, kept by the shell.
    pub held: RefCell<std::collections::BTreeMap<String, HashSet<String>>>,
    /// Settings changed since the shell last took them.
    pub edited: RefCell<Option<Settings>>,
    /// Rows changed outside a call (the scan): the shell tells the screen.
    pending: std::cell::Cell<bool>,
    env: Env,
    sound: Option<SharedPlayer>,
    songs: Option<Rc<crate::songs::Songs>>,
    /// The noteskins of the song folders, listed on a thread of their own
    /// (`crate::library::noteskins`): put in the rows when they come.
    skins: RefCell<Option<std::sync::mpsc::Receiver<Skins>>>,
    /// The song folders' announcers, listed on a thread of their own,
    /// and what came.
    announcers: RefCell<Option<std::sync::mpsc::Receiver<Arc<[DiskAnnouncer]>>>>,
    found: RefCell<Arc<[DiskAnnouncer]>>,
    /// The shares read (or one deleted and the rest read) on a thread
    /// (`crate::share`): into the dialog's feed when they come.
    shares: RefCell<
        Option<(
            SharesFeed,
            std::sync::mpsc::Receiver<crate::share::ListingAnswer>,
        )>,
    >,
    /// The sound outputs being listed on a thread (it may be slow).
    outputs: RefCell<Option<std::sync::mpsc::Receiver<Listed>>>,
    /// Options → Plugins (`crate::sources::plugins`): the plugins folder
    /// as last read, and its reading on a thread.
    plugins: RefCell<PluginsPage>,
}

/// The sound outputs as a listing gave them, or why it failed.
type Listed = Result<ddi_ui::state::settings::SoundOutputs, String>;

/// The plugins folder as Options → Plugins last read it.
#[derive(Default)]
struct PluginsPage {
    scan: Option<plugins::Scan>,
    /// Being read, and whether its end is told (Look again; not the
    /// page's opening).
    reading: Option<(std::sync::mpsc::Receiver<plugins::Scan>, bool)>,
    /// The plugins its last read gave a fresh start (their program
    /// replaced after they were off for the run): their rows say so until
    /// the folder is read again.
    fresh: std::collections::BTreeSet<String>,
}

/// Looks for the announcers on a thread (ours where there is no library).
fn list_announcers(
    songs: Option<&Rc<crate::songs::Songs>>,
) -> std::sync::mpsc::Receiver<Arc<[DiskAnnouncer]>> {
    let folders = songs.map(|s| s.folders()).unwrap_or_default();
    let wake = songs.and_then(|s| s.wake.borrow().clone());
    crate::os::background("ddi-announcers", wake, move || {
        crate::library::announcers::found(&folders)
    })
}

impl Shared {
    /// The plugins folder read on a thread (the page's opening, Look
    /// again: `tell`, its end said in the notice).
    fn read_plugins(&self, tell: bool) {
        let wake = self.songs.as_ref().and_then(|s| s.wake.borrow().clone());
        let rx = crate::os::background("ddi-plugins", wake, plugins::scan);
        self.plugins.borrow_mut().reading = Some((rx, tell));
        self.plugins_changed();
    }

    /// What Options → Plugins shows now.
    fn plugins_view(&self) -> section::PluginsView {
        let page = self.plugins.borrow();
        plugins::view(
            page.scan.as_ref(),
            page.reading.is_some(),
            &page.fresh,
            self.songs.as_deref(),
        )
    }

    /// Options → Plugins made again from what is known now.
    fn plugins_changed(&self) {
        let view = self.plugins_view();
        self.model.borrow_mut().world.sections = vec![section::section(&view)];
    }

    /// The plugins installed as last read.
    fn installed(&self) -> Vec<ddi_source_host::Installed> {
        self.plugins
            .borrow()
            .scan
            .as_ref()
            .map(plugins::Scan::installed)
            .unwrap_or_default()
    }

    /// The plugins folder read, when its thread is done: the host told
    /// what is installed now, the section made again.
    fn take_plugins(&self) -> bool {
        let got = self
            .plugins
            .borrow()
            .reading
            .as_ref()
            .and_then(|(rx, tell)| rx.try_recv().ok().map(|s| (s, *tell)));
        let Some((scan, tell)) = got else {
            return false;
        };
        let installed = scan.installed();
        {
            let mut page = self.plugins.borrow_mut();
            page.reading = None;
            page.scan = Some(scan);
        }
        let fresh = plugins::installed_again(self.songs.as_deref(), installed.clone());
        self.plugins.borrow_mut().fresh = fresh;
        if tell {
            use ddi_l10n::msg::sources as msg;
            self.model.borrow_mut().notice = if installed.is_empty() {
                msg::plugins_notice_looked_none()
            } else {
                msg::plugins_notice_looked(installed.len())
            }
            .into();
        }
        self.plugins_changed();
        true
    }

    /// The rows sent to the screen now, from inside a call.
    fn send(&self, cx: &mut Cx) {
        *self.feed.borrow_mut() = Some(self.model.borrow().data());
        cx.broadcast(Message::new(OPTIONS_CHANGED));
    }

    /// Options → Plugins' rows (`OptionsPlatform::section_row`).
    fn plugins_row(self: &Rc<Self>, call: &OptionsCall, cx: &mut Cx) {
        use ddi_l10n::msg::sources as msg;
        let songs = self.songs.as_deref();
        match call {
            OptionsCall::Action { id, button } if id == section::FOLDER => {
                if *button == 0 {
                    if let Err(e) = plugins::open_folder() {
                        self.model.borrow_mut().notice =
                            msg::plugins_notice_not_opened(ddi_ui::screens::errors::error_text(&e))
                                .into();
                    }
                } else {
                    self.read_plugins(true);
                }
            }
            // A plugin's card: Enable or Disable, or its details' dialog (its
            // page and its digest's copy asked of the shell from there).
            OptionsCall::Action { id, button } => {
                match section::press(&self.plugins_view(), id, *button) {
                    Some(section::Press::Switch(p, on)) => self.switch_asking(&p.id, on, cx),
                    Some(section::Press::Details(p)) => {
                        cx.overlay(section::dialog(self.env.clone(), p.clone()), true);
                    }
                    None => {}
                }
            }
            OptionsCall::Change { id, index } if id == section::THIS_COMPUTER => {
                let on = *index == 1;
                plugins::switch_this_computer(songs, &self.installed(), on);
                self.model.borrow_mut().notice = if on {
                    msg::plugins_notice_this_computer_on()
                } else {
                    msg::plugins_notice_this_computer_off()
                }
                .into();
            }
            // The count's Reset at Basic, a plugin switched back off.
            OptionsCall::Change { id, index } => {
                if let Some(plugin) = section::plugin_of(id) {
                    self.switch_asking(plugin, *index == 1, cx);
                }
            }
            OptionsCall::Leave
            | OptionsCall::Choose { .. }
            | OptionsCall::Index
            | OptionsCall::Reveal { .. }
            | OptionsCall::Tick => {}
        }
        self.plugins_changed();
    }

    /// The installed plugin `id` switched off, or on once the player says
    /// so (Keep it off chosen first; it stays off meanwhile).
    fn switch_asking(self: &Rc<Self>, id: &str, on: bool, cx: &mut Cx) {
        use ddi_l10n::msg::sources as msg;
        let Some(plugin) = self.installed().into_iter().find(|i| i.id() == id) else {
            return;
        };
        let name = plugin
            .manifest
            .name
            .get(ddi_l10n::current().tag)
            .to_string();
        if !on {
            self.switch(&plugin, false, &name);
            return;
        }
        if plugins::switched_on().contains(plugin.id()) {
            return;
        }
        let shared = self.clone();
        let (yes_name, publisher) = (name.clone(), plugin.manifest.publisher.clone());
        let dialog = ddi_ui::screens::dialog::ConfirmDialog::new(
            self.env.clone(),
            &msg::plugins_ask_title(name.as_str()),
            &msg::plugins_ask_body(name.as_str(), publisher.as_str()),
            &msg::plugins_ask_yes(),
            Rc::new(move |cx| {
                shared.switch(&plugin, true, &yes_name);
                shared.plugins_changed();
                shared.send(cx);
            }),
        )
        .with_no(&msg::plugins_ask_no())
        .named("plugin-switch-on");
        cx.overlay(dialog, true);
    }

    /// Plugin `p` switched as asked, and the notice says so.
    fn switch(&self, p: &ddi_source_host::Installed, on: bool, name: &str) {
        use ddi_l10n::msg::sources as msg;
        let notice =
            match plugins::switch_plugin(self.songs.as_deref(), &self.installed(), p.id(), on) {
                Ok(()) if on => msg::plugins_notice_on(name),
                Ok(()) => msg::plugins_notice_off(name),
                Err(e) => ddi_ui::screens::errors::error_text(&e.to_string()),
            };
        self.model.borrow_mut().notice = notice.into();
    }

    /// The announcers looked for again (one was made or removed).
    fn list_announcers(&self) {
        *self.announcers.borrow_mut() = Some(list_announcers(self.songs.as_ref()));
    }

    /// The controllers connected changed: the rows say so.
    pub fn set_pads(&self, pads: Vec<ConnectedPad>, ui: &mut Ui) {
        if pads == self.model.borrow().world.connected {
            return;
        }
        self.model.borrow_mut().world.connected = pads;
        *self.feed.borrow_mut() = Some(self.model.borrow().data());
        ui.broadcast(Message::new(OPTIONS_CHANGED));
    }

    /// The sound output or the display in use changed: their cards say
    /// so, the next frame, and the outputs are listed again.
    pub fn devices_changed(&self) {
        self.list_outputs();
        self.refresh();
    }

    /// The sound outputs listed on a thread, where the game opens any
    /// (one listing at a time): in the rows when they come
    /// ([`Shared::take_outputs`]).
    fn list_outputs(&self) {
        if self.outputs.borrow().is_some() {
            return;
        }
        let list = self.sound.as_ref().and_then(|s| s.borrow().audio.lister());
        if let Some(list) = list {
            let wake = self.songs.as_ref().and_then(|s| s.wake.borrow().clone());
            let rx = crate::os::background("ddi-sound-outputs", wake, list);
            *self.outputs.borrow_mut() = Some(rx);
        }
    }

    /// The outputs listed, when their thread is done: whether the rows
    /// changed. Where it failed, what was listed before stays.
    fn take_outputs(&self) -> bool {
        use std::sync::mpsc::TryRecvError;
        let got = match self.outputs.borrow().as_ref().map(|rx| rx.try_recv()) {
            None | Some(Err(TryRecvError::Empty)) => return false,
            Some(Ok(listed)) => listed,
            Some(Err(TryRecvError::Disconnected)) => Err("the listing's thread ended".into()),
        };
        *self.outputs.borrow_mut() = None;
        let outputs = match got {
            Ok(outputs) => Some(outputs),
            Err(error) => {
                ddi_log::warn!(target: "ddi::audio", error, "the sound outputs were not listed");
                return false;
            }
        };
        let mut m = self.model.borrow_mut();
        if m.world.outputs == outputs {
            return false;
        }
        m.world.outputs = outputs;
        true
    }

    /// The song folders changed (or what the scan found): the rows say
    /// so, the next frame.
    pub fn set_folders(&self, folders: Vec<String>, note: String) {
        {
            let mut m = self.model.borrow_mut();
            if m.world.folders.as_ref() == Some(&folders) && m.world.library_note == note {
                return;
            }
            m.world.folders = Some(folders);
            m.world.library_note = note;
        }
        self.refresh();
    }

    /// The play history's import: the plays kept so far while it runs
    /// (`None`: none runs), its report when it ends, the plays kept now.
    /// The rows say so, the next frame.
    pub fn set_import(
        &self,
        importing: Option<usize>,
        report: Option<ddi_ui::state::history::ImportReport>,
        plays: usize,
    ) {
        {
            let mut m = self.model.borrow_mut();
            // `None`: the notice as it is.
            let notice = match (&report, importing) {
                (Some(r), _) => Some(r.notice()),
                (None, Some(0)) => Some(ddi_l10n::msg::options::notice_importing().into()),
                (None, Some(n)) => Some(ddi_l10n::msg::options::notice_importing_kept(n).into()),
                (None, None) => None,
            };
            let reading = crate::history::reading();
            if m.world.importing_plays == importing.is_some()
                && m.world.reading_plays == reading
                && m.world.plays == plays
                && notice.as_ref().is_none_or(|n| *n == m.notice)
            {
                return;
            }
            m.world.importing_plays = importing.is_some();
            m.world.reading_plays = reading;
            m.world.plays = plays;
            if let Some(n) = notice {
                m.notice = n;
            }
        }
        self.refresh();
    }

    /// The rows made again from the model: the screen is told the next
    /// frame.
    fn refresh(&self) {
        *self.feed.borrow_mut() = Some(self.model.borrow().data());
        self.pending.set(true);
    }

    /// The shares dialog's listing, when its thread is done: the feed
    /// filled, [`options_shell::SHARES_CHANGED`] to broadcast.
    pub fn take_shares(&self) -> bool {
        let got = self
            .shares
            .borrow()
            .as_ref()
            .and_then(|(feed, rx)| rx.try_recv().ok().map(|v| (feed.clone(), v)));
        let Some((feed, (token, result))) = got else {
            return false;
        };
        *self.shares.borrow_mut() = None;
        // What the token may do kept for the Share dialog too.
        *feed.borrow_mut() = match crate::share::told(&token, result) {
            Ok(l) => ddi_ui::screens::data::SharesView::from_listing(l, crate::share::link_of),
            Err(e) => ddi_ui::screens::data::SharesView::failed(e),
        };
        true
    }

    /// Whether the rows changed since the screen was last told.
    pub fn take_pending(&self) -> bool {
        if self.take_plugins() {
            self.refresh();
        }
        if self.take_outputs() {
            self.refresh();
        }
        let skins = self
            .skins
            .borrow()
            .as_ref()
            .and_then(|rx| rx.try_recv().ok());
        if let Some((skins, parameters)) = skins {
            *self.skins.borrow_mut() = None;
            // Not `complete`: a skin chosen on another machine stays chosen.
            self.model.borrow_mut().set_noteskins(skins, false, false);
            self.model.borrow_mut().set_skin_parameters(parameters);
            self.refresh();
        }
        let announcers = self
            .announcers
            .borrow()
            .as_ref()
            .and_then(|rx| rx.try_recv().ok());
        if let Some(found) = announcers {
            *self.announcers.borrow_mut() = None;
            let list: Vec<ddi_library::announcer::Kept> =
                found.iter().map(|a| a.kept.clone()).collect();
            // Not `complete`, as for skins: a folder away for now (a
            // drive unplugged) keeps its announcer chosen.
            let made = crate::library::announcers::made()
                .iter()
                .map(DiskAnnouncer::key)
                .collect();
            {
                let mut m = self.model.borrow_mut();
                m.set_announcers_kept(&list, false);
                m.world.made_announcers = made;
            }
            *self.found.borrow_mut() = found;
            self.refresh();
        }
        // The system's reduced motion read again (the window came back):
        // As the system's words and picture follow it (round PX-M).
        let system = crate::shell::system_motion();
        if self.model.borrow().world.system_motion != system {
            self.model.borrow_mut().world.system_motion = system;
            self.refresh();
        }
        self.pending.replace(false)
    }

    /// The settings as edited, once after each change.
    pub fn take_edited(&self) -> Option<Settings> {
        self.edited.borrow_mut().take()
    }

    /// The settings as the field preview shows them: as edited, on the
    /// layout picked for the preview.
    pub fn preview_settings(&self) -> Settings {
        self.model.borrow().preview_settings()
    }
}

/// The noteskins one can choose, `(key, name)`, and the parameters they
/// declare.
type Skins = (Vec<(String, String)>, crate::library::noteskins::Parameters);

/// The options screen on the stored settings, and what the shell keeps of
/// it.
pub fn screen(
    env: &Env,
    sound: Option<SharedPlayer>,
    songs: Option<Rc<crate::songs::Songs>>,
) -> (OptionsScreen, Rc<Shared>) {
    screen_in(env, sound, songs, None)
}

/// [`screen`] opened from `room` (round ST3): This room its first
/// section, shown first.
pub fn screen_in(
    env: &Env,
    sound: Option<SharedPlayer>,
    songs: Option<Rc<crate::songs::Songs>>,
    room: Option<ddi_ui::state::room::SharedRoom>,
) -> (OptionsScreen, Rc<Shared>) {
    // The game's own sounds' outlines for the spectra (round PX-F).
    ddi_shell::sound_outlines();
    // The bundled skins at once, as the run read them once; the folders'
    // when their walk is done.
    let noteskins = ahead_skins();
    let skin_parameters = bundled_parameters(&noteskins);
    let world = World {
        platform: ddi_ui::screens::data::Platform::Desktop,
        pads_supported: true,
        library_styles: songs.as_ref().map_or_else(Vec::new, |s| s.library_styles()),
        noteskins,
        skin_parameters,
        plays: songs
            .as_ref()
            .and_then(|s| s.plays.as_ref())
            .map_or(0, |p| p.history().len()),
        reading_plays: crate::history::reading(),
        folders: songs.as_ref().map(|s| {
            s.folders()
                .iter()
                .map(|p| p.display().to_string())
                .collect()
        }),
        library_note: songs.as_ref().map(|s| s.folders_note()).unwrap_or_default(),
        share_url: crate::share::base(),
        share_url_custom: crate::share::base_is_custom(),
        twitch: crate::online::twitch_row(),
        // Desktop asks no system for reduced motion (round PX-M): As the
        // system says so, and moves as Off does.
        // Read again as Settings opens (round PX-M).
        system_motion: {
            crate::shell::read_system_motion();
            crate::shell::system_motion()
        },
        ..World::default()
    };
    let mut model = OptionsModel::new(Settings::load(), world);
    let in_room = room.is_some();
    if let Some(room) = room {
        model = model.with_room(room);
    }
    let model = Rc::new(RefCell::new(model));
    let feed = OptionsFeed::default();
    let shared = Rc::new(Shared {
        model: model.clone(),
        feed: feed.clone(),
        held: RefCell::default(),
        edited: RefCell::default(),
        pending: std::cell::Cell::new(false),
        env: env.clone(),
        shares: RefCell::default(),
        skins: RefCell::new(songs.as_ref().map(|s| {
            let folders = s.folders();
            let wake = s.wake.borrow().clone();
            crate::os::background("ddi-noteskins", wake, move || {
                let skins = crate::library::noteskins::all(&folders);
                let choices = crate::library::noteskins::choices(&skins);
                let parameters = crate::library::noteskins::parameters(&skins, &choices);
                (choices, parameters)
            })
        })),
        // Ours too where there is no library.
        announcers: RefCell::new(Some(list_announcers(songs.as_ref()))),
        found: RefCell::default(),
        outputs: RefCell::default(),
        plugins: RefCell::default(),
        sound,
        songs,
    });
    // Options → Plugins, from the plugins folder read off the frame.
    shared.read_plugins(false);
    shared.list_outputs();
    let shell = options_shell::shell(
        env.clone(),
        model.clone(),
        feed.clone(),
        Rc::new(Desktop(shared.clone())),
    );
    let data = model.borrow().data();
    let screen = OptionsScreen::new(env.clone(), data, None)
        .with_shell(shell, feed)
        .with_pictures(options_shell::pictures(model.clone()));
    let screen = if in_room { screen.on_room() } else { screen };
    (screen, shared)
}

/// The skins Settings' pictures may be drawn ahead with on desktop
/// (round PL): the bundled ones alone (a folder's skin would run its Lua
/// while the player idles, plan `ui-levels` section 45), from
/// what the run read of them once
/// ([`crate::library::noteskins::bundled_once`]); which of them have their
/// Lua off asked each time.
pub fn ahead_skins() -> Vec<(String, String)> {
    crate::library::noteskins::choices(&crate::library::noteskins::bundled_once().skins)
}

/// The options' model Settings' pictures are drawn ahead from (round PL,
/// `ddi_ui::screens::options::ahead`): `settings` over `skins` (of
/// [`ahead_skins`], through `ahead::skins`) and the parameters they
/// declare, as the run read them once; nothing read on a thread (the
/// folders' skins come with Settings itself).
pub fn ahead_model(settings: Settings, skins: Option<&[(String, String)]>) -> Rc<RefCell<OptionsModel>> {
    Rc::new(RefCell::new(OptionsModel::new(settings, ahead_world(skins))))
}

/// The world of [`ahead_model`].
fn ahead_world(skins: Option<&[(String, String)]>) -> World {
    let noteskins = skins.map(<[_]>::to_vec).unwrap_or_default();
    let skin_parameters = bundled_parameters(&noteskins);
    World {
        platform: ddi_ui::screens::data::Platform::Desktop,
        pads_supported: true,
        noteskins,
        skin_parameters,
        system_motion: crate::shell::system_motion(),
        ..World::default()
    }
}

/// The parameters the bundled skins among `noteskins` declare, as the
/// run read them once ([`crate::library::noteskins::bundled_once`]).
fn bundled_parameters(noteskins: &[(String, String)]) -> crate::library::noteskins::Parameters {
    crate::library::noteskins::bundled_once()
        .parameters
        .iter()
        .filter(|(k, _)| noteskins.iter().any(|(n, _)| n == *k))
        .map(|(k, p)| (k.clone(), p.clone()))
        .collect()
}

/// Round S6A: the model drawing ahead is made from, the bundled skins'
/// index and their metrics read once a run, is the one read afresh each
/// time before.
#[cfg(test)]
#[test]
fn the_skins_drawn_ahead_with_are_read_once_and_the_same() {
    let fresh = || {
        let bundled = crate::library::noteskins::bundled();
        let noteskins = crate::library::noteskins::choices(&bundled);
        let skin_parameters = crate::library::noteskins::parameters(&bundled, &noteskins);
        World {
            platform: ddi_ui::screens::data::Platform::Desktop,
            pads_supported: true,
            noteskins,
            skin_parameters,
            system_motion: crate::shell::system_motion(),
            ..World::default()
        }
    };
    let skins = ahead_skins();
    let world = ahead_world(Some(&ddi_ui::screens::options::ahead::skins(&skins, &Settings::default())));
    assert!(!world.noteskins.is_empty() && !world.skin_parameters.is_empty(), "{world:?}");
    assert_eq!(world, fresh());
    // Round S6B: Settings' opener reads them so too, the same.
    let opened = ahead_skins();
    assert_eq!((&opened, &bundled_parameters(&opened)), (&fresh().noteskins, &fresh().skin_parameters));
}

/// The sound outputs in Settings, on a made-up list of them: read on a
/// thread as Settings opens and again as their row does, never by another
/// row; one chosen, the menus' sound goes there and comes back.
#[cfg(test)]
#[test]
fn the_sound_outputs_are_listed_and_the_one_chosen_plays() {
    use crate::audio::outputs_tests::{HEADSET, SPEAKERS, menus, output, system};
    use ddi_ui::screens::options_model::SOUND_OUTPUT;
    let made = system(&[SPEAKERS, HEADSET], None);
    let player = crate::preview::Player::with(menus(&made), |_| None);
    let sound: SharedPlayer = Rc::new(RefCell::new(player));
    let env = Env::new(
        Rc::new(ddi_theme::Infinito::new()),
        Rc::new(|s: &str| s.to_string()),
    );
    let (_screen, shared) = screen(&env, Some(sound.clone()), None);
    let listed = || {
        while shared.outputs.borrow().is_some() {
            shared.take_pending();
            std::thread::yield_now();
        }
        shared.model.borrow().world.outputs.clone().expect("listed")
    };
    let first = listed();
    assert_eq!(first.default.as_deref(), Some(SPEAKERS.name));
    assert_eq!(first.list, [output(&SPEAKERS), output(&HEADSET)]);

    // The headset chosen, as a tile does it.
    let platform = Desktop(shared.clone());
    let choose = |i: usize| {
        shared.model.borrow_mut().change(SOUND_OUTPUT, i);
        platform.changed(&shared.model.borrow());
        let plays = || sound.borrow().audio.info().map(|i| i.device);
        let before = plays();
        while plays() == before {
            sound.borrow_mut().tick();
            std::thread::yield_now();
        }
        plays()
    };
    assert_eq!(choose(2).as_deref(), Some(HEADSET.name));

    made.unplug(&HEADSET);
    platform.choosing("volume");
    assert!(shared.outputs.borrow().is_none());
    platform.choosing(SOUND_OUTPUT);
    assert_eq!(listed().list, [output(&SPEAKERS)]);
    assert_eq!(choose(0).as_deref(), Some(SPEAKERS.name));
}

/// A reset of the settings puts the log's level back at once, as it does
/// the rest.
#[cfg(test)]
#[test]
fn the_log_follows_a_reset_of_the_settings() {
    use ddi_ui::state::settings::LogLevel;
    crate::logging::install();
    let default = Settings::default().log_level.name();
    let (default, _) =
        crate::logging::filter_for(default, crate::logging::given(), crate::start_log::on());
    for reset in [Reset::Settings, Reset::Everything] {
        let settings = Settings {
            log_level: LogLevel::Debug,
            ..Settings::default()
        };
        crate::logging::follow(&settings);
        settings.save();
        let env = Env::new(
            Rc::new(ddi_theme::Infinito::new()),
            Rc::new(|s: &str| s.to_string()),
        );
        let (_screen, shared) = screen(&env, None, None);
        assert_eq!(shared.model.borrow().settings.log_level, LogLevel::Debug);
        shared.model.borrow_mut().reset(&reset);
        Desktop(shared.clone()).changed(&shared.model.borrow());
        assert_eq!(ddi_log::filter(), default);
    }
}

/// A listing that fails keeps what was listed, and names no output.
#[cfg(test)]
#[test]
fn a_listing_of_the_sound_outputs_that_fails_changes_nothing() {
    use crate::audio::outputs_tests::{SPEAKERS, menus, system};
    let made = system(&[SPEAKERS], None);
    let player = crate::preview::Player::with(menus(&made), |_| None);
    let env = Env::new(
        Rc::new(ddi_theme::Infinito::new()),
        Rc::new(|s: &str| s.to_string()),
    );
    let (_screen, shared) = screen(&env, Some(Rc::new(RefCell::new(player))), None);
    let (tx, rx) = std::sync::mpsc::channel();
    *shared.outputs.borrow_mut() = Some(rx);
    let before = shared.model.borrow().world.outputs.clone();
    tx.send(Err("no".into())).unwrap();
    assert!(!shared.take_outputs());
    assert_eq!(shared.model.borrow().world.outputs, before);
    assert!(shared.outputs.borrow().is_none(), "asked for again next time");
    // Its thread never started.
    *shared.outputs.borrow_mut() = Some(std::sync::mpsc::channel().1);
    assert!(!shared.take_outputs() && shared.outputs.borrow().is_none());
}

/// The options' platform on desktop.
struct Desktop(Rc<Shared>);

/// Today as the export's file name has it (`YYYY-MM-DD`, UTC).
fn today() -> String {
    let mut time = ddi_ui::state::history::local_time(crate::clock::epoch_ms(), 0);
    // "YYYY-MM-DD HH:MM": the date.
    time.truncate(time.find(' ').unwrap_or(time.len()));
    time
}

impl Desktop {
    /// The shares read on a thread (after deleting `delete`, if any),
    /// polled by the shell ([`Shared::take_shares`]).
    fn shares_on_thread(&self, into: SharesFeed, delete: Option<String>) {
        let token = Settings::load().share_token;
        let wake = self.0.songs.as_ref().and_then(|s| s.wake.borrow().clone());
        let rx = crate::os::background("ddi-shares", wake, move || {
            let result = match delete {
                Some(id) => crate::share::delete(&token, &id)
                    .and_then(|()| crate::share::shares_listing(&token)),
                None => crate::share::shares_listing(&token),
            };
            (token, result)
        });
        *self.0.shares.borrow_mut() = Some((into, rx));
    }
}

/// The song the volume sample plays: the first bundled one with music.
fn sample_song() -> Option<String> {
    sample::bundled().into_iter().map(|s| s.id).next()
}

impl Desktop {
    /// The line of announcer `key` as `values` will pick it (an
    /// announcer's parameter's tile, round LR: that value set, nothing
    /// stored), picked on the preview's line thread.
    fn line_with(
        &self,
        key: &str,
        values: &ddi_ui::state::settings::Values,
    ) -> Option<(crate::library::announcers::DiskAnnouncer, crate::preview::LineAsk)> {
        let found = self.0.found.borrow();
        let a = found.iter().find(|a| a.key() == key)?;
        let ask = crate::preview::LineAsk::Chosen {
            values: values.clone(),
            lang: ddi_l10n::current().tag.to_string(),
            pick: pick(),
        };
        Some((a.clone(), ask))
    }

    /// A line of the announcer chosen, where one is: the scene's own take
    /// where it names one (an announcer's tag's tile, round PN), else as
    /// `voice` will pick it (a scene's
    /// [`Scene::voice`](ddi_ui::state::sound_preview::Scene)), else as the
    /// player's choices do.
    fn line(
        &self,
        voice: Option<&ddi_ui::state::settings::Values>,
        take: Option<&str>,
    ) -> Option<(crate::library::announcers::DiskAnnouncer, crate::preview::LineAsk)> {
        // At None of the lines, silent as Off (plan `announcer-revamp`,
        // 2.24).
        let key = self.0.model.borrow().settings.voice()?.to_string();
        if let Some(take) = take {
            let found = self.0.found.borrow();
            let a = found.iter().find(|a| a.key() == key)?;
            return Some((a.clone(), crate::preview::LineAsk::Sound(take.into())));
        }
        let values = match voice {
            Some(values) => values.clone(),
            None => self.0.model.borrow().settings.announcer_params(&key),
        };
        self.line_with(&key, &values)
    }
}

/// Which of a line's sounds is said (the clock's nanoseconds: any).
fn pick() -> usize {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.subsec_nanos() as usize)
}

impl OptionsPlatform for Desktop {
    /// The build, the system, the window's backend and refresh rate, and
    /// the sound output's settings (`crate::diagnostics`).
    fn diagnostics(&self) -> ddi_platform::diagnostics::Facts {
        match &self.0.sound {
            Some(sound) => crate::diagnostics::facts(Some(&sound.borrow().audio)),
            None => crate::diagnostics::facts(None),
        }
    }

    fn sample(&self, play: bool, volume: f32, _cx: &mut Cx) -> bool {
        let (Some(sound), Some(song)) = (&self.0.sound, sample_song()) else {
            return false;
        };
        sound.borrow_mut().sample(&song, play, volume)
    }

    /// Every kept play waits to be judged again under `rules`; the
    /// history's thread works them out (`crate::history::Rework`).
    fn rejudge(&self, rules: &ddi_ui::state::settings::RuleChoice) {
        let Some(songs) = self.0.songs.as_ref() else {
            return;
        };
        if let Some(plays) = &songs.plays {
            plays.rejudge(rules, None, |r| {
                if let Err(e) = r {
                    ddi_log::warn!(target: "ddi::history", error = %ddi_session::said::other(&e), "plays not judged again");
                }
            });
        }
        if let Some(r) = songs.rework.borrow_mut().as_mut() {
            r.library_changed();
        }
    }

    fn volume(&self, volume: f32) {
        if let Some(sound) = &self.0.sound {
            sound.borrow_mut().set_volume(volume);
        }
    }

    fn announce(&self, key: &str, volume: f32, share: f32, _cx: &mut Cx) {
        let Some(sound) = &self.0.sound else {
            return;
        };
        // A line as the player's choices pick it, picked on the line's
        // thread (a pack's script never run on the window's).
        let values = self.0.model.borrow().settings.announcer_params(key);
        if let Some((a, ask)) = self.line_with(key, &values) {
            let mut p = sound.borrow_mut();
            p.set_volume(volume);
            p.announce(&a, ask, share);
        }
    }

    /// The volumes' preview and a chooser's tiles' (round PX-B): the
    /// sample song's excerpt, a line of the announcer chosen (as the
    /// player's choices have it), the event sounds, looping on the audio
    /// clock ([`crate::preview::mix`]); what is heard of it answered to
    /// the pictures while it plays.
    fn preview(
        &self,
        scene: Option<&ddi_ui::state::sound_preview::Scene>,
        levels: ddi_ui::state::sound_preview::Levels,
        _cx: &mut Cx,
    ) -> bool {
        use ddi_ui::state::sound_preview;
        let Some(sound) = &self.0.sound else {
            return false;
        };
        let Some(scene) = scene else {
            sound_preview::listen(None);
            sound.borrow_mut().preview(None, levels, None, None);
            return false;
        };
        let song = sample_song().and_then(|id| crate::preview::PreviewSong::bundled(&id));
        let line = self.line(scene.voice.as_ref(), scene.take.as_deref());
        let on = sound
            .borrow_mut()
            .preview(Some(scene.clone()), levels, song, line);
        let player = Rc::downgrade(sound);
        sound_preview::listen(Some(Rc::new(move || {
            player.upgrade()?.try_borrow().ok()?.heard()
        })));
        on
    }

    fn preview_levels(&self, levels: ddi_ui::state::sound_preview::Levels) {
        if let Some(sound) = &self.0.sound {
            sound.borrow_mut().preview_levels(levels);
        }
    }

    /// The share's song select over the options: Back closes it there.
    fn open_share(&self, id: &str, cx: &mut Cx) -> bool {
        let Some(songs) = &self.0.songs else {
            return false;
        };
        if let Some(sound) = &self.0.sound {
            sound.borrow_mut().pause();
        }
        cx.request(ddi_ui::UiRequest::FieldPreview(None));
        songs.open_share(id.to_string());
        cx.push(crate::songs::shared_screen(
            &self.0.env,
            songs,
            self.0.sound.clone(),
        ));
        true
    }

    fn list_shares(&self, into: SharesFeed) {
        self.shares_on_thread(into, None);
    }

    fn delete_share(&self, id: &str, into: SharesFeed) {
        self.shares_on_thread(into, Some(id.to_string()));
    }

    /// The history as JSON lines, one a play (the web's export), to a
    /// file the player names.
    fn export(&self) {
        let Some(plays) = self.0.songs.as_ref().and_then(|s| s.plays.clone()) else {
            return;
        };
        let Some(path) = crate::os::dialog(|| {
            rfd::FileDialog::new()
                .set_file_name(format!("ditoditoinfinito-plays-{}.jsonl", today()))
                .save_file()
        }) else {
            return;
        };
        let out = Rc::new(RefCell::new(String::new()));
        let (shared, o) = (self.0.clone(), out.clone());
        plays.export(
            50,
            move |lines| o.borrow_mut().push_str(&lines),
            move |r| {
                let notice = match r.and_then(|n| {
                    std::fs::write(&path, out.borrow().as_bytes())
                        .map(|_| n)
                        .map_err(|e| e.to_string())
                }) {
                    Ok(n) => {
                        ddi_l10n::msg::options::notice_exported_to(n, path.display().to_string())
                    }
                    Err(e) => ddi_l10n::msg::options::notice_export_failed(
                        ddi_ui::screens::errors::error_text(&e),
                    ),
                };
                shared.model.borrow_mut().notice = notice.into();
                shared.refresh();
            },
        );
    }

    /// Plays from an export the player picks, imported on a thread
    /// (`crate::history::Rework::import`); the rows follow it
    /// ([`Shared::set_import`]).
    fn import_plays(&self, _cx: &mut Cx) {
        let Some(songs) = &self.0.songs else {
            return;
        };
        let Some(path) = crate::os::dialog(|| {
            rfd::FileDialog::new()
                .add_filter(
                    ddi_l10n::msg::options::history_file_kind(),
                    &["jsonl", "ndjson", "json", "txt"],
                )
                .pick_file()
        }) else {
            return;
        };
        if !songs.import_plays(path) {
            self.0.model.borrow_mut().notice = ddi_l10n::msg::options::notice_import_busy().into();
            self.0.refresh();
        }
    }

    /// The song folders are forgotten (the settings' part, the folders'
    /// songs' offsets, is the model's); nothing in them is deleted.
    /// Noteskins are read in place too: none is stored to remove; an
    /// announcer made in the studio is deleted.
    fn remove(&self, reset: &Reset) {
        if let Reset::Announcer(key) = reset {
            let removed = crate::library::announcers::remove_made(key);
            {
                let mut m = self.0.model.borrow_mut();
                use ddi_l10n::msg::options as msg;
                m.notice = match removed {
                    Ok(_) => msg::notice_announcer_removed(),
                    Err(e) => {
                        msg::notice_announcer_not_removed(ddi_ui::screens::errors::error_text(&e))
                    }
                }
                .into();
            }
            self.0.list_announcers();
            self.0.refresh();
        }
        // Round TW1b: the Twitch access deleted on the server.
        if *reset == Reset::Twitch {
            crate::online::disconnect_twitch();
        }
        if matches!(reset, Reset::Songs | Reset::Everything)
            && let Some(s) = &self.0.songs
        {
            s.forget_all();
        }
        // Everything: This computer and every plugin switched off too.
        if *reset == Reset::Everything {
            plugins::all_off(self.0.songs.as_deref());
            self.0.plugins_changed();
            self.0.refresh();
        }
        // The plays folder emptied (every play's two files): the history's
        // reset, and everything's.
        if matches!(reset, Reset::History | Reset::Everything)
            && let Some(plays) = self.0.songs.as_ref().and_then(|s| s.plays.clone())
        {
            let (shared, p) = (self.0.clone(), plays.clone());
            let alone = *reset == Reset::History;
            // A history still being read is never merged in after it.
            crate::history::forget_reading();
            plays.remove_all(move |r| {
                {
                    let mut m = shared.model.borrow_mut();
                    use ddi_l10n::msg::options as msg;
                    m.notice = match r {
                        Ok(()) if alone => msg::notice_history_deleted(),
                        Ok(()) => msg::notice_everything_reset(),
                        Err(e) => {
                            msg::notice_history_not_deleted(ddi_ui::screens::errors::error_text(&e))
                        }
                    }
                    .into();
                    m.world.plays = p.history().len();
                }
                shared.refresh();
            });
        }
    }

    fn held(&self, id: &str) -> HashSet<String> {
        self.0.held.borrow().get(id).cloned().unwrap_or_default()
    }

    fn section_row(&self, call: &OptionsCall, cx: &mut Cx) {
        self.0.plugins_row(call, cx);
    }

    fn connect_twitch_chat(
        &self,
        level: ddi_chat::Level,
        done: ddi_ui::screens::online_home::ConnectDone,
        cx: &mut Cx,
    ) {
        crate::online::connect_twitch_chat(&self.0.env, level, done, cx);
    }

    // Round PC: the row follows the sign-in while Settings shows.
    fn twitch(&self) -> Option<ddi_ui::screens::options_model::TwitchRow> {
        Some(crate::online::twitch_row())
    }

    fn check_twitch(&self) {
        crate::online::check_twitch();
    }

    fn changed(&self, model: &OptionsModel) {
        self.0.env.follow_cursor(&model.settings);
        // As the preview shows them: on the layout picked for it.
        *self.0.edited.borrow_mut() = Some(model.preview_settings());
        // Another sound output chosen: the menus' sound goes there now.
        if let Some(sound) = &self.0.sound {
            sound.borrow_mut().audio.settings_changed();
        }
        // The log's level, file and form, which a reset changes too.
        crate::logging::follow(&model.settings);
    }

    /// The outputs there are now, listed again as their row is opened.
    fn choosing(&self, id: &str) {
        if id == ddi_ui::screens::options_model::SOUND_OUTPUT {
            self.0.list_outputs();
        }
    }

    fn motion(&self, model: &OptionsModel) {
        let system = ddi_ui::state::settings::system_motion().unwrap_or(false);
        self.0.env.follow_motion(model.settings.reduced_motion, system);
    }

    /// Back to the caller under it, or calibration's menu above it;
    /// the demo play is the web's (a WebGL2 check).
    fn leave(&self, to: Leave, cx: &mut Cx) {
        if let Some(sound) = &self.0.sound {
            sound.borrow_mut().pause();
        }
        cx.request(ddi_ui::UiRequest::FieldPreview(None));
        match to {
            Leave::Back => cx.close(false),
            Leave::Calibrate => {
                if let Some(songs) = &self.0.songs {
                    cx.push(crate::calibrate::menu(
                        &self.0.env,
                        songs,
                        self.0.sound.clone(),
                    ));
                }
            }
            Leave::Studio => {
                if let (Some(songs), Some(sound)) = (&self.0.songs, &self.0.sound) {
                    // One studio a draft: one left with work under way
                    // (recordings still read or decoded) is the one
                    // opened again.
                    let living = songs.studio.borrow().clone();
                    if let Some(studio) = living {
                        cx.push(studio.reopened());
                        return;
                    }
                    let shared = self.0.clone();
                    let studio = crate::studio::Studio::new(
                        &self.0.env,
                        sound.clone(),
                        songs.play.clone(),
                        Some(Rc::new(move || shared.list_announcers())),
                    );
                    cx.push(studio.screen());
                    *songs.studio.borrow_mut() = Some(studio);
                }
            }
            // Over Options, changing its model (so that its next change
            // keeps what was set there); Back comes back to it.
            Leave::Experimental => cx.push(ddi_ui::screens::experimental::screen(
                &self.0.env,
                ddi_ui::screens::options_shell::experimental_store(
                    self.0.model.clone(),
                    self.0.feed.clone(),
                ),
                Rc::new(|cx| cx.close(true)),
                Some(Rc::new(crate::cache::DesktopCache)),
                Some(Rc::new(crate::logging::Host)),
            )),
            // Not offered on desktop.
            Leave::Demo { .. } => {}
        }
    }

    fn add_folder(&self, _cx: &mut Cx) {
        if let Some(s) = &self.0.songs {
            s.add_folders(crate::os::pick(true));
        }
    }

    fn remove_folder(&self, index: usize) {
        if let Some(s) = &self.0.songs {
            s.remove_folder(index);
        }
    }

    fn rescan(&self) {
        if let Some(s) = &self.0.songs {
            s.rescan(s.folders());
        }
    }
}
