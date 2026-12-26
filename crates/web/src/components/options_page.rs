//! Options at `#/options` (plan `ui-core`, step 6.3): our theme's
//! `OptionsScreen` on the app's canvas over the whole window, on the
//! player's settings (`ddi.settings.v1` in `localStorage`, the same
//! migrations: `ddi_ui::state::settings`), each change saved as it is
//! made (`ddi_ui::screens::options_model`).
//!
//! The page keeps what is the browser's: the controllers connected
//! (polled: some browsers show a pad only once a button is pressed), the
//! noteskins and the library's counts read from storage, the volume
//! sample (an audio context made inside the press, `crate::preview`), the
//! play history's export and import (a hidden file input the screen's
//! Import clicks inside the press, or an export dropped on the page),
//! removing imported songs, noteskins and announcers, and the chosen
//! announcer's sample line (`crate::announcers::speak_sample`). The
//! bind dialog takes controllers' presses as they are (the UI core hands
//! a pad's edges on raw while it is open).
//!
//! `window.__DDI_DEBUG.options` says what the page knows (the sample,
//! the noteskins, the controllers); `__DDI_DEBUG.ui.theme` what the
//! screen shows (`section`, `optionId`, `value`, `rows`, `notice`,
//! `preview`).

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::{Rc, Weak};

use crate::component::{Component, Context, NodeRef};
use ddi_chart::Layout;
use ddi_l10n::msg::options as m;
use ddi_ui::screens::Env as ThemeEnv;
use ddi_ui::screens::errors::error_text;
use ddi_ui::screens::options::{OPTIONS_CHANGED, OptionsFeed, OptionsScreen};
use ddi_ui::screens::options_model::{OptionsModel, Reset, Sample, SystemMotion, World};
use ddi_ui::screens::options_shell::{self, Leave, OptionsPlatform, SHARES_CHANGED, SharesFeed};
use ddi_ui::{Cx, UiRequest};
use gloo::events::{EventListener, EventListenerOptions};
use gloo::timers::callback::Interval;
use wasm_bindgen::JsCast;
use wasm_bindgen::JsValue;
use web_sys::{AudioBuffer, HtmlElement, HtmlInputElement};

use crate::ui_host::{self, Host, UiPage};
use crate::import;
use crate::preview::Preview;
use crate::router::{PlayRoute, Route};
use crate::settings::Settings;
use crate::songs::{Library, ManifestEntry, clear_imported};
use crate::web::files::{self, carries_files};

/// How often the controllers connected are compared with those shown.
const PAD_REFRESH_MS: u32 = 300;

pub(crate) enum Msg {
    /// The library: a bundled song for the volume sample, the imported
    /// songs, the shared background images, the layouts it has charts
    /// for.
    Library(Option<ManifestEntry>, usize, usize, Vec<Layout>),
    Noteskins(Result<crate::noteskins::Choices, String>),
    Announcers(Result<ddi_session::announcer::kept::Listed, String>),
    AnnouncerRemoved(Result<(), String>),
    /// The system's reduced motion changed (round PX-M): As the system's
    /// words and picture follow it.
    SystemMotion(bool),
    PadsTick,
    ImportChanged,
    HistoryChanged,
    SampleStarted(Preview),
    SampleDecoded(AudioBuffer),
    SampleEnded,
    PlaysExported(Result<usize, String>),
    /// A file to import plays from (picked or dropped).
    ImportPlays(web_sys::Blob),
    /// Plays kept so far by the import.
    PlaysImporting(usize),
    PlaysImported(ddi_ui::state::history::ImportReport),
    ResetDone(Reset, Result<(), String>),
    NoteskinRemoved(Result<(), String>),
    /// The history deleted; whether that was all asked (else part of
    /// resetting everything, which says so itself).
    HistoryReset(Result<(), String>, bool),
    Failed(String),
}

/// What the screen's calls and the page share.
struct Shared {
    link: crate::component::Scope<OptionsPage>,
    model: Rc<RefCell<OptionsModel>>,
    feed: OptionsFeed,
    host: RefCell<Option<Weak<RefCell<Host>>>>,
    env: RefCell<Option<ThemeEnv>>,
    sample_song: RefCell<Option<ManifestEntry>>,
    sample: RefCell<Option<Preview>>,
    /// The announcer's sample line speaking.
    voice: RefCell<Option<crate::announcers::Sample>>,
    pads: RefCell<Option<crate::web::gamepad::Gamepads>>,
    /// The field preview's settings, handed over as they are edited.
    field: RefCell<Option<Rc<RefCell<Option<Settings>>>>>,
    /// The play history's import's file input (hidden; Import clicks it).
    plays_input: NodeRef,
}

pub(crate) struct OptionsPage {
    ui: UiPage,
    shared: Rc<Shared>,
    history_seen: u64,
    _pad_refresh: Option<Interval>,
    /// The import's input's and the page's drop listeners.
    _listeners: Vec<EventListener>,
}

impl Component for OptionsPage {
    type Message = Msg;
    type Properties = ();

    fn create(ctx: &Context<Self>) -> Self {
        // The game's own sounds' outlines for the spectra (round PX-F).
        ddi_shell::sound_outlines();
        ctx.link().send_future(async {
            let shared = match crate::web::idb::Db::open().await {
                Ok(db) => crate::songs::shared_paths(&db).await.map_or(0, |p| p.len()),
                Err(_) => 0,
            };
            match Library::load().await {
                Ok(l) => {
                    let styles = crate::select_data::library_styles(&l);
                    Msg::Library(
                        l.bundled.into_iter().next(),
                        l.imported.len(),
                        shared,
                        styles,
                    )
                }
                Err(_) => Msg::Library(None, 0, shared, Vec::new()),
            }
        });
        ctx.link()
            .send_future(async { Msg::Noteskins(crate::noteskins::choices().await) });
        ctx.link()
            .send_future(async { Msg::Announcers(crate::announcers::choices().await) });
        import::watch(Some(ctx.link().callback(|_| Msg::ImportChanged)));
        {
            let link = ctx.link().clone();
            crate::history::watch(Some(Rc::new(move || {
                link.send_message(Msg::HistoryChanged)
            })));
        }
        let settings = Settings::load();
        let world = World {
            plays: crate::history::plays().history().len(),
            importing: import::status().0.is_some(),
            share_url: crate::share::base(),
            share_url_custom: crate::share::base_is_custom(),
            privacy_signal: crate::errors::privacy_signal(),
            twitch: crate::online::twitch_row(),
            system_motion: SystemMotion::Known(crate::web::display::system_reduced()),
            ..World::default()
        };
        let mut model = OptionsModel::new(settings, world);
        // The skins as last read this session, at once (read again above):
        // the home's Look shows every skin of its tile from its first
        // frame, its stills kept already where drawn ahead (round PL
        // follow-up: before, its first frames had the player's alone).
        if let Some(c) = crate::noteskins::choices_cached() {
            model.set_noteskins(c.skins.clone(), c.default_lua_off.is_some(), c.complete);
            model.set_skin_parameters(c.parameters.clone());
        }
        let shared = Rc::new(Shared {
            link: ctx.link().clone(),
            model: Rc::new(RefCell::new(model)),
            feed: Rc::new(RefCell::new(None)),
            host: RefCell::new(None),
            env: RefCell::new(None),
            sample_song: RefCell::new(None),
            sample: RefCell::new(None),
            voice: RefCell::new(None),
            pads: RefCell::new(None),
            field: RefCell::new(None),
            plays_input: NodeRef::default(),
        });
        let link = ctx.link().clone();
        OptionsPage {
            ui: UiPage::default(),
            shared,
            history_seen: crate::history::plays().generation(),
            _pad_refresh: Some(Interval::new(PAD_REFRESH_MS, move || {
                link.send_message(Msg::PadsTick)
            })),
            _listeners: Vec::new(),
        }
    }

    fn rendered(&mut self, ctx: &Context<Self>, first_render: bool) {
        if first_render {
            self.start(ctx);
        }
    }

    fn update(&mut self, _ctx: &Context<Self>, msg: Self::Message) -> bool {
        let s = &self.shared;
        match msg {
            Msg::Library(song, imported, shared, styles) => {
                let mut m = s.model.borrow_mut();
                m.world.sample = if song.is_some() {
                    Sample::Ready
                } else {
                    Sample::None
                };
                m.world.imported = imported;
                m.world.shared = shared;
                m.world.library_styles = styles;
                m.follow_style();
                drop(m);
                *s.sample_song.borrow_mut() = song;
                send(s);
            }
            Msg::Noteskins(Ok(c)) => {
                s.model.borrow_mut().set_noteskins(
                    c.skins,
                    c.default_lua_off.is_some(),
                    c.complete,
                );
                s.model.borrow_mut().set_skin_parameters(c.parameters);
                // A chosen skin let go: the preview follows.
                if let Some(f) = s.field.borrow().as_ref() {
                    *f.borrow_mut() = Some(s.model.borrow().preview_settings());
                }
                send(s);
            }
            // Neither storage nor the bundled skins could be read (another
            // tab upgrading storage, the network): the choice stays.
            Msg::Noteskins(Err(e)) => ddi_log::warn!(
                target: "ddi::skin",
                error = %ddi_session::said::js_error(&e),
                "the skins to choose from were not read"
            ),
            // A record that did not read: the listing is not whole, and
            // the choice stays (round R5D).
            Msg::Announcers(Ok(listed)) => {
                if !listed.whole {
                    ddi_log::warn!(
                        target: "ddi::announcer",
                        "an announcer kept was not read"
                    );
                }
                s.model
                    .borrow_mut()
                    .set_announcers_kept(&listed.kept, listed.whole);
                send(s);
            }
            // Storage or ours could not be read: the choice stays, and the
            // player is told (round R5D).
            Msg::Announcers(Err(e)) => {
                ddi_log::warn!(
                    target: "ddi::announcer",
                    error = %ddi_session::said::js_error(&e),
                    "the announcers kept were not read"
                );
                s.model.borrow_mut().notice =
                    m::notice_announcers_not_listed(error_text(&e)).into();
                send(s);
            }
            Msg::AnnouncerRemoved(r) => {
                s.model.borrow_mut().notice = match r {
                    Ok(()) => m::notice_announcer_removed(),
                    Err(e) => m::notice_announcer_not_removed(error_text(&e)),
                }
                .into();
                s.link
                    .send_future(async { Msg::Announcers(crate::announcers::choices().await) });
                send(s);
            }
            Msg::PadsTick => {
                let Some(g) = s.pads.borrow().clone() else {
                    return false;
                };
                let pads = g.connected();
                if pads != s.model.borrow().world.connected {
                    s.model.borrow_mut().world.connected = pads;
                    send(s);
                }
            }
            Msg::SystemMotion(reduce) => {
                let now = SystemMotion::Known(reduce);
                if now != s.model.borrow().world.system_motion {
                    s.model.borrow_mut().world.system_motion = now;
                    send(s);
                }
            }
            Msg::ImportChanged => {
                let importing = import::status().0.is_some();
                if importing != s.model.borrow().world.importing {
                    s.model.borrow_mut().world.importing = importing;
                    send(s);
                }
            }
            Msg::HistoryChanged => {
                let plays = crate::history::plays();
                if plays.generation() != self.history_seen {
                    self.history_seen = plays.generation();
                    s.model.borrow_mut().world.plays = plays.history().len();
                    send(s);
                }
            }
            Msg::SampleStarted(preview) => {
                let load = preview.load();
                let link = s.link.clone();
                wasm_bindgen_futures::spawn_local(async move {
                    link.send_message(match load.await {
                        Ok(buffer) => Msg::SampleDecoded(buffer),
                        Err(e) => {
                            ddi_log::warn!(target: "ddi::audio", error = %ddi_session::said::js_error(&e), "the volume's sample was not decoded");
                            Msg::SampleEnded
                        }
                    });
                });
                *s.sample.borrow_mut() = Some(preview);
            }
            Msg::SampleDecoded(buffer) => {
                let volume = s.model.borrow().settings.volume;
                let link = s.link.clone();
                let failed = s.sample.borrow_mut().as_mut().is_some_and(|p| {
                    p.play(&buffer, volume, move || link.send_message(Msg::SampleEnded))
                        .is_err()
                });
                if failed {
                    stop_sample(s);
                }
            }
            Msg::SampleEnded => stop_sample(s),
            Msg::PlaysExported(r) => {
                s.model.borrow_mut().notice = match r {
                    Ok(n) => m::notice_exported(n),
                    Err(e) => m::notice_export_failed(error_text(&e)),
                }
                .into();
                send(s);
            }
            Msg::ImportPlays(file) => {
                if s.model.borrow().world.importing_plays {
                    return false;
                }
                {
                    let mut m = s.model.borrow_mut();
                    m.world.importing_plays = true;
                    m.notice = ddi_l10n::msg::options::notice_importing().into();
                }
                send(s);
                let link = s.link.clone();
                s.link.send_future(async move {
                    let report = crate::history::import(file, move |n| {
                        link.send_message(Msg::PlaysImporting(n))
                    })
                    .await;
                    Msg::PlaysImported(report)
                });
            }
            Msg::PlaysImporting(n) => {
                let mut m = s.model.borrow_mut();
                if m.world.importing_plays {
                    m.notice = ddi_l10n::msg::options::notice_importing_kept(n).into();
                    drop(m);
                    send(s);
                }
            }
            Msg::PlaysImported(report) => {
                {
                    let mut m = s.model.borrow_mut();
                    m.world.importing_plays = false;
                    m.notice = report.notice();
                    m.world.plays = crate::history::plays().history().len();
                }
                send(s);
            }
            Msg::ResetDone(r, result) => {
                {
                    let mut m = s.model.borrow_mut();
                    m.notice = match (&r, result) {
                        (_, Err(e)) => {
                            ddi_l10n::msg::options::notice_songs_not_removed(error_text(&e))
                        }
                        (Reset::Everything, Ok(())) => {
                            ddi_l10n::msg::options::notice_everything_removed()
                        }
                        (_, Ok(())) => ddi_l10n::msg::options::notice_songs_removed(),
                    }
                    .into();
                    m.world.imported = 0;
                    m.world.shared = 0;
                }
                s.link
                    .send_future(async { Msg::Noteskins(crate::noteskins::choices().await) });
                s.link
                    .send_future(async { Msg::Announcers(crate::announcers::choices().await) });
                send(s);
            }
            Msg::HistoryReset(r, alone) => {
                {
                    let mut m = s.model.borrow_mut();
                    match r {
                        Ok(()) if alone => {
                            m.notice = ddi_l10n::msg::options::notice_history_deleted().into()
                        }
                        Ok(()) => {}
                        Err(e) => {
                            m.notice =
                                ddi_l10n::msg::options::notice_history_not_deleted(error_text(&e))
                                    .into()
                        }
                    }
                    m.world.plays = crate::history::plays().history().len();
                }
                send(s);
            }
            Msg::NoteskinRemoved(r) => {
                s.model.borrow_mut().notice = match r {
                    Err(e) => m::notice_noteskin_not_removed(error_text(&e)),
                    Ok(_) => m::notice_noteskin_removed(),
                }
                .into();
                s.link
                    .send_future(async { Msg::Noteskins(crate::noteskins::choices().await) });
                send(s);
            }
            Msg::Failed(e) => {
                self.ui.fail(e);
                return true;
            }
        }
        false
    }

    fn view(&self, ctx: &Context<Self>) {
        self.ui.view(ctx, "select-page options-page");
    }

    fn destroy(&mut self, _ctx: &Context<Self>) {
        import::watch(None);
        crate::history::watch(None);
        stop_sample(&self.shared);
        self.shared.voice.borrow_mut().take();
        // A preview playing stops with the page, however it is left.
        ddi_ui::state::sound_preview::listen(None);
        crate::sound_preview::stop();
        self.ui.destroy(&["options", "ui"]);
    }
}

impl OptionsPage {
    fn start(&mut self, ctx: &Context<Self>) {
        self._listeners = import_listeners(ctx.root(), &self.shared, ctx);
        // The system's reduced motion, followed while Settings is open.
        if let Some(q) = crate::web::display::reduced_motion_query() {
            let link = ctx.link().clone();
            self._listeners.push(EventListener::new(&q, "change", move |e| {
                let reduce = js_sys::Reflect::get(e, &"matches".into())
                    .ok()
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                link.send_message(Msg::SystemMotion(reduce));
            }));
        }
        let theme = ui_host::theme_host();
        let env = theme.env().clone();
        *self.shared.env.borrow_mut() = Some(env.clone());
        let shell = options_shell::shell(
            env.clone(),
            self.shared.model.clone(),
            self.shared.feed.clone(),
            Rc::new(Web(self.shared.clone())),
        );
        // Opened from a room's screens (round ST3): This room first, and
        // opened on it the first time.
        let in_room = crate::room::settings_room();
        let opens_on_room = in_room.as_ref().is_some_and(|(_, opens)| *opens);
        if let Some((room, _)) = in_room {
            let mut m = self.shared.model.borrow_mut();
            m.room = Some(ddi_ui::screens::options_room::RoomPart::new(room));
        }
        let data = self.shared.model.borrow().data();
        let screen = OptionsScreen::new(env, data, None)
            .with_position(crate::router::saved_options())
            .with_shell(shell, self.shared.feed.clone())
            .with_pictures(options_shell::pictures(self.shared.model.clone()));
        let screen = if opens_on_room { screen.on_room() } else { screen };
        let mut ui = crate::ui_host::theme_ui();
        ui.push(screen);
        let extra: ui_host::DebugFn = {
            let shared = self.shared.clone();
            Box::new(move |obj: &js_sys::Object| debug_into(&shared, obj))
        };
        let Some(started) = self
            .ui
            .start(ctx, ui, Some(theme), Some(extra), Msg::Failed)
        else {
            return;
        };
        *self.shared.host.borrow_mut() = Some(Rc::downgrade(&started.0));
        *self.shared.pads.borrow_mut() = started.2.clone();
        let field = ui_host::field_settings(&started.0);
        *field.borrow_mut() = Some(self.shared.model.borrow().preview_settings());
        *self.shared.field.borrow_mut() = Some(field);
        self.shared.model.borrow_mut().world.pads_supported = started.2.is_some();
        send(&self.shared);
        ctx.link().send_message(Msg::PadsTick);
    }
}

/// What an export is: its file types, for the picker.
const PLAYS_ACCEPT: &str =
    ".jsonl,.ndjson,.json,.txt,application/x-ndjson,application/json,text/plain";

/// The play history's import: a hidden file input (the screen's Import
/// clicks it) and a file dropped anywhere on the page.
fn import_listeners(
    root: &HtmlElement,
    shared: &Rc<Shared>,
    ctx: &Context<OptionsPage>,
) -> Vec<EventListener> {
    let mut out = Vec::new();
    let input = files::file_input(root, Some(PLAYS_ACCEPT), false);
    let _ = input.set_attribute("aria-hidden", "true");
    let _ = input.set_attribute("data-ddi", "import-plays");
    input.set_hidden(true);
    shared.plays_input.set(&input);
    {
        let link = ctx.link().clone();
        let el = input.clone();
        out.push(EventListener::new(&input, "change", move |_| {
            let Some(input) = el.dyn_ref::<HtmlInputElement>() else {
                return;
            };
            let file = input.files().and_then(|l| l.get(0));
            // Cleared so the same file again is a change too.
            input.set_value("");
            if let Some(file) = file {
                link.send_message(Msg::ImportPlays(file.into()));
            }
        }));
    }
    let Some(window) = web_sys::window() else {
        return out;
    };
    let opts = EventListenerOptions::enable_prevent_default();
    out.push(EventListener::new_with_options(
        &window,
        "dragover",
        opts,
        move |e| {
            if let Some(e) = e.dyn_ref::<web_sys::DragEvent>()
                && carries_files(e)
            {
                // Without this the browser opens the file instead.
                e.prevent_default();
            }
        },
    ));
    let link = ctx.link().clone();
    out.push(EventListener::new_with_options(
        &window,
        "drop",
        opts,
        move |e| {
            let Some(e) = e.dyn_ref::<web_sys::DragEvent>() else {
                return;
            };
            let Some(dt) = e.data_transfer().filter(|_| carries_files(e)) else {
                return;
            };
            e.prevent_default();
            if let Some(file) = dt.files().and_then(|l| l.get(0)) {
                link.send_message(Msg::ImportPlays(file.into()));
            }
        },
    ));
    out
}

/// Puts the rows in the feed and tells the screen, once the host is free.
fn send(shared: &Rc<Shared>) {
    *shared.feed.borrow_mut() = Some(shared.model.borrow().data());
    if let Some(weak) = shared.host.borrow().clone() {
        ui_host::broadcast_soon(weak, OPTIONS_CHANGED);
    }
}

fn stop_sample(shared: &Rc<Shared>) {
    // Dropping the preview closes its audio context.
    shared.sample.borrow_mut().take();
    let mut m = shared.model.borrow_mut();
    if m.world.sample == Sample::Playing {
        m.world.sample = Sample::Ready;
        drop(m);
        send(shared);
    }
}

/// What the page does for the screen ([`OptionsPlatform`]).
struct Web(Rc<Shared>);

impl OptionsPlatform for Web {
    /// The build, the system and browser, the backend, and the sound and
    /// refresh rate as the last play measured them (`crate::diagnostics`).
    fn diagnostics(&self) -> ddi_platform::diagnostics::Facts {
        crate::diagnostics::facts()
    }

    fn sample(&self, play: bool, _volume: f32, cx: &mut Cx) -> bool {
        let shared = &self.0;
        if !play {
            shared.sample.borrow_mut().take();
            return false;
        }
        let Some(song) = shared.sample_song.borrow().clone() else {
            return false;
        };
        // A pad's press on a page with no activation yet: a context made
        // now could not start (the browser would say so); the next key,
        // click or tap plays it.
        if (!cx.in_gesture() || cx.menu_from_pad()) && !crate::web::autoplay::may_start() {
            return false;
        }
        // Inside the press itself (Safari).
        match Preview::start(&song) {
            Ok(p) => {
                shared.link.send_message(Msg::SampleStarted(p));
                true
            }
            Err(e) => {
                ddi_log::warn!(target: "ddi::audio", error = %ddi_session::said::js_error(&e), "the volume's sample has no sound");
                false
            }
        }
    }

    fn rejudge(&self, rules: &ddi_ui::state::settings::RuleChoice) {
        crate::history::rejudge(rules);
    }

    fn volume(&self, volume: f32) {
        if let Some(p) = self.0.sample.borrow().as_ref() {
            p.set_volume(volume);
        }
    }

    /// The volumes' preview and a chooser's tiles' (round PX-B,
    /// [`crate::sound_preview`]): its context made inside the press, as
    /// the volume sample's; a pad's press on a page with no activation
    /// yet plays nothing (nothing is heard, the picture rests), and what
    /// played before stops all the same: never another tile's scene
    /// heard under this one.
    fn preview(
        &self,
        scene: Option<&ddi_ui::state::sound_preview::Scene>,
        levels: ddi_ui::state::sound_preview::Levels,
        cx: &mut Cx,
    ) -> bool {
        use ddi_ui::state::sound_preview;
        let may = (cx.in_gesture() && !cx.menu_from_pad()) || crate::web::autoplay::may_start();
        let Some(scene) = scene.filter(|_| may) else {
            sound_preview::listen(None);
            crate::sound_preview::stop();
            return false;
        };
        // The song sample's context gives way.
        stop_sample(&self.0);
        let song = self.0.sample_song.borrow().clone();
        // At None of the lines, silent as Off (plan `announcer-revamp`,
        // 2.24).
        let announcer = self.0.model.borrow().settings.voice().map(str::to_string);
        let on = crate::sound_preview::start(scene.clone(), levels, song, announcer);
        sound_preview::listen(Some(Rc::new(crate::sound_preview::heard)));
        on
    }

    fn preview_levels(&self, levels: ddi_ui::state::sound_preview::Levels) {
        crate::sound_preview::set_levels(levels);
    }

    /// A context made inside the press (as the volume sample's), the line
    /// read and decoded after.
    fn announce(&self, key: &str, volume: f32, share: f32, cx: &mut Cx) {
        if (!cx.in_gesture() || cx.menu_from_pad()) && !crate::web::autoplay::may_start() {
            return;
        }
        // One line at a time: the last one's context closes.
        self.0.voice.borrow_mut().take();
        match crate::announcers::speak_sample(key, volume, share) {
            Ok(v) => *self.0.voice.borrow_mut() = Some(v),
            // (Its own sound could not be made: `WebAudio::new`'s words
            // name nothing of the announcer's.)
            Err(_) => ddi_session::announcer::sample_not_played(key, "no sound"),
        }
    }

    fn export(&self) {
        let link = self.0.link.clone();
        crate::history::export(move |r| link.send_message(Msg::PlaysExported(r)));
    }

    /// The file picker, inside the press (a browser opens it only from a
    /// key, a click or a tap: not from a controller's press).
    fn import_plays(&self, cx: &mut Cx) {
        if !cx.in_gesture() || cx.menu_from_pad() {
            self.0.model.borrow_mut().notice =
                ddi_l10n::msg::options::notice_import_gesture().into();
            send(&self.0);
            return;
        }
        if let Some(input) = self.0.plays_input.cast::<HtmlInputElement>() {
            input.click();
        }
    }

    /// The shares read on a task; the dialog told through its feed.
    fn list_shares(&self, into: SharesFeed) {
        let host = self.0.host.borrow().clone();
        wasm_bindgen_futures::spawn_local(async move {
            let token = Settings::load().share_token;
            let view = match crate::share::list(&token).await {
                Ok(v) => v,
                Err(e) => ddi_ui::screens::data::SharesView::failed(e),
            };
            *into.borrow_mut() = view;
            if let Some(h) = host {
                ui_host::broadcast_soon(h, SHARES_CHANGED);
            }
        });
    }

    /// The share's page in this tab (`#/s/<id>`): Back returns here.
    fn open_share(&self, id: &str, cx: &mut Cx) -> bool {
        cx.request(ddi_ui::UiRequest::Navigate(
            crate::router::Route::Shared { id: id.to_string() }.to_hash(),
        ));
        true
    }

    fn delete_share(&self, id: &str, into: SharesFeed) {
        let host = self.0.host.borrow().clone();
        let id = id.to_string();
        wasm_bindgen_futures::spawn_local(async move {
            let token = Settings::load().share_token;
            let view = match crate::share::delete(&token, &id).await {
                Ok(()) => crate::share::list(&token).await,
                Err(e) => Err(e),
            };
            *into.borrow_mut() = match view {
                Ok(v) => v,
                Err(e) => ddi_ui::screens::data::SharesView::failed(e),
            };
            if let Some(h) = host {
                ui_host::broadcast_soon(h, SHARES_CHANGED);
            }
        });
    }

    fn remove(&self, reset: &Reset) {
        let link = self.0.link.clone();
        match reset.clone() {
            // The settings' part alone.
            Reset::Settings | Reset::Advanced(_) => {}
            reset @ (Reset::Songs | Reset::Everything) => {
                // Everything: the play history too.
                if reset == Reset::Everything {
                    let l = link.clone();
                    crate::history::remove_all(move |r| {
                        l.send_message(Msg::HistoryReset(r, false))
                    });
                }
                wasm_bindgen_futures::spawn_local(async move {
                    let r = clear_imported().await;
                    link.send_message(Msg::ResetDone(reset, r));
                });
            }
            Reset::Noteskin(key) => {
                wasm_bindgen_futures::spawn_local(async move {
                    let r = crate::noteskins::delete(&key).await;
                    link.send_message(Msg::NoteskinRemoved(r));
                });
            }
            Reset::Announcer(key) => {
                self.0.voice.borrow_mut().take();
                wasm_bindgen_futures::spawn_local(async move {
                    let r = crate::announcers::delete(&key).await;
                    link.send_message(Msg::AnnouncerRemoved(r));
                });
            }
            // Round TW1b: the Twitch access deleted on the server.
            Reset::Twitch => crate::online::disconnect_twitch(),
            // The `plays` and `play_summaries` stores emptied.
            Reset::History => {
                crate::history::remove_all(move |r| link.send_message(Msg::HistoryReset(r, true)));
            }
        }
    }

    // Round TW3: the page leaves for the trip through Twitch.
    fn connect_twitch_chat(
        &self,
        level: ddi_chat::Level,
        _done: ddi_ui::screens::online_home::ConnectDone,
        _cx: &mut Cx,
    ) {
        crate::online::connect_twitch_chat(level);
    }

    // Round PC: the row follows the sign-in while Settings shows.
    fn twitch(&self) -> Option<ddi_ui::screens::options_model::TwitchRow> {
        Some(crate::online::twitch_row())
    }

    fn check_twitch(&self) {
        crate::online::check_twitch();
    }

    fn held(&self, id: &str) -> HashSet<String> {
        self.0
            .pads
            .borrow()
            .as_ref()
            .map_or_else(HashSet::new, |g| {
                g.pads()
                    .into_iter()
                    .filter(|p| p.id == id)
                    .flat_map(|p| p.active)
                    .map(|c| c.to_string())
                    .collect()
            })
    }

    fn changed(&self, model: &OptionsModel) {
        if let Some(env) = self.0.env.borrow().as_ref() {
            env.follow_cursor(&model.settings);
        }
        // The preview shows the settings as edited, from the next frame.
        if let Some(f) = self.0.field.borrow().as_ref() {
            *f.borrow_mut() = Some(model.preview_settings());
        }
        // The log's level, which a reset changes too.
        crate::logging::follow(&model.settings);
    }

    fn motion(&self, _model: &OptionsModel) {
        follow_motion(&self.0);
    }

    fn leave(&self, to: Leave, cx: &mut Cx) {
        let route = match to {
            Leave::Back => {
                cx.request(UiRequest::Back);
                return;
            }
            Leave::Calibrate => Route::Calibrate,
            Leave::Studio => Route::Studio,
            Leave::Experimental => Route::Experimental,
            Leave::Demo { gl } => Route::Play(PlayRoute {
                force_gl: gl,
                auto: true,
                ..PlayRoute::song("some-things-must", 2)
            }),
        };
        cx.request(UiRequest::Navigate(route.to_hash()));
    }
}

/// Reduced motion as the settings now say, followed at once.
fn follow_motion(shared: &Rc<Shared>) {
    let Some(env) = shared.env.borrow().clone() else {
        return;
    };
    let setting = shared.model.borrow().settings.reduced_motion;
    env.follow_motion(setting, crate::web::display::system_reduced());
}

/// `__DDI_DEBUG.options`.
fn debug_into(shared: &Shared, obj: &js_sys::Object) {
    let set = |o: &js_sys::Object, k: &str, v: JsValue| {
        let _ = js_sys::Reflect::set(o, &k.into(), &v);
    };
    let m = shared.model.borrow();
    let o = js_sys::Object::new();
    set(
        &o,
        "sample",
        match m.world.sample {
            Sample::None => "none",
            Sample::Ready => "ready",
            Sample::Playing => "playing",
        }
        .into(),
    );
    set(&o, "playing", shared.sample.borrow().is_some().into());
    // The sound preview (round PX-B): what its graph was given.
    if let Ok(v) = js_sys::JSON::parse(&crate::sound_preview::debug().to_string()) {
        set(&o, "preview", v);
    }
    let skins = js_sys::Array::new();
    for (k, _) in &m.world.noteskins {
        skins.push(&k.as_str().into());
    }
    set(&o, "noteskins", skins.into());
    let announcers = js_sys::Array::new();
    for (k, _) in &m.world.announcers {
        announcers.push(&k.as_str().into());
    }
    set(&o, "announcers", announcers.into());
    // The last sample line: `{spoken}` or `{error}`.
    if let Some(r) = crate::announcers::spoken() {
        let a = js_sys::Object::new();
        match r {
            Ok(path) => set(&a, "spoken", path.as_str().into()),
            Err(e) => set(&a, "error", e.as_str().into()),
        }
        set(&o, "announcer", a.into());
    }
    let pads = js_sys::Array::new();
    for p in &m.world.connected {
        pads.push(&p.id.as_str().into());
    }
    set(&o, "pads", pads.into());
    set(&o, "bindLayout", m.bind_layout.id.as_str().into());
    set(&o, "notice", m.notice.as_str().into());
    set(&o, "imported", (m.world.imported as f64).into());
    set(&o, "plays", (m.world.plays as f64).into());
    set(&o, "importingPlays", m.world.importing_plays.into());
    set(obj, "options", o.into());
}
