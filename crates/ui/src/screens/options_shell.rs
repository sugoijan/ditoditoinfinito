//! The options screen's shell on the player's settings, for any platform:
//! a call changes the [`OptionsModel`] (saved as it goes) or opens a
//! dialog (bind, a key, a confirmation); what only the platform can do
//! (the volume sample, the export, removing songs, going elsewhere) goes
//! to its [`OptionsPlatform`].

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use super::Env;
use super::dialog::ConfirmDialog;
use super::options::{OPTIONS_CHANGED, OptionsCall, OptionsFeed, OptionsShell};
use super::options_dialogs::{BindDialog, KeyDialog};
use super::online_home::ConnectDone;
use super::options_model::{Act, Effect, OptionsModel, Reset, Sample};
use crate::message::Message;
use crate::screen::Cx;
use crate::state::bind::BindFlow;
use ddi_platform::DeviceId;

/// Where the options lead.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leave {
    /// Return to the screen that opened Options.
    Back,
    Calibrate,
    /// Autoplay a bundled song (on WebGL2).
    Demo {
        gl: bool,
    },
    /// The announcer studio (plan `announcer-studio`).
    Studio,
    /// The experimental settings (`super::experimental`;
    /// plan `ui-levels`, stage 4).
    Experimental,
}

/// What the platform does for the options.
pub trait OptionsPlatform {
    /// Starts (inside the press: an audio context is made) or stops the
    /// volume sample; whether it plays now.
    fn sample(&self, play: bool, volume: f32, cx: &mut Cx) -> bool;
    /// The volume changed (a sample playing follows it).
    fn volume(&self, _volume: f32) {}
    /// Speaks a line of announcer `key` (`select music intro`, else any)
    /// at `share` of the music volume `volume`, inside the press that
    /// chose it or moved its volume (plan `announcers`, step 3).
    fn announce(&self, _key: &str, _volume: f32, _share: f32, _cx: &mut Cx) {}
    /// Plays `scene` over and over at `levels` (round PX-B,
    /// [`crate::state::sound_preview`]), in place of any preview or sample
    /// playing, inside the press that opened the dial or moved the focus
    /// (a browser starts sound only there; where it refuses, nothing
    /// plays and nothing is heard); `None` stops it. While it plays, the
    /// platform answers [`crate::state::sound_preview::heard`]. Whether
    /// it plays (or is on its way, decoding).
    fn preview(
        &self,
        _scene: Option<&crate::state::sound_preview::Scene>,
        _levels: crate::state::sound_preview::Levels,
        _cx: &mut Cx,
    ) -> bool {
        false
    }
    /// The preview playing follows `levels` from now.
    fn preview_levels(&self, _levels: crate::state::sound_preview::Levels) {}
    /// Downloads the play history (the platform says how it went, in
    /// the model's notice, later).
    fn export(&self);
    /// Judges the kept plays again under `rules`, those chosen now
    /// (`crate::state::history::Plays::rejudge`; the shell's reworker
    /// does the judging behind the screens).
    fn rejudge(&self, _rules: &crate::state::settings::RuleChoice) {}
    /// Imports plays from an export the player picks (the picker, inside
    /// the press); the platform says how it went in the model's notice
    /// and `World::importing_plays`.
    fn import_plays(&self, _cx: &mut Cx) {}
    /// The storage's part of a confirmed reset or removal (imported songs,
    /// a noteskin), after the settings' part is done.
    fn remove(&self, reset: &Reset);
    /// The controls controller `id` holds now.
    fn held(&self, _id: &str) -> HashSet<String> {
        HashSet::new()
    }
    /// A setting changed: what the platform shows of the settings
    /// follows them.
    fn changed(&self, _model: &OptionsModel) {}
    /// The choices of row `id` are being opened: what they are read from
    /// may be read again (desktop's sound outputs), the rows following it
    /// through the feed when it comes.
    fn choosing(&self, _id: &str) {}
    /// Reduced motion may have changed: followed at once.
    fn motion(&self, _model: &OptionsModel) {}
    /// Goes to another screen.
    fn leave(&self, to: Leave, cx: &mut Cx);
    /// Song folders (desktop, `World::folders`): add one (the picker,
    /// inside the press), forget the one at `index`, read them all again.
    /// The platform puts the new list in the model and sends it.
    fn add_folder(&self, _cx: &mut Cx) {}
    fn remove_folder(&self, _index: usize) {}
    fn rescan(&self) {}
    /// Reads the shares the token may see into `into` (state `Loading`
    /// meanwhile) and broadcasts [`SHARES_CHANGED`] when they are there;
    /// `delete_share` deletes one and reads them again the same way.
    fn list_shares(&self, _into: SharesFeed) {}
    fn delete_share(&self, _id: &str, _into: SharesFeed) {}
    /// Starts the trip through Twitch for this device's chat (round TW3:
    /// "Twitch chat in rooms" turned on at `level` where the Twitch access
    /// lacks the chat's scope; `crate::state::twitch::want_chat_scope`).
    /// The web leaves the page (the setting made by itself on its return,
    /// `Online::connect_twitch_chat`); desktop shows the trip's dialog and
    /// tells `done` how it ended. Where the platform has no online state,
    /// nothing.
    fn connect_twitch_chat(&self, _level: ddi_chat::Level, _done: ConnectDone, _cx: &mut Cx) {}
    /// Data and privacy's Twitch access as the platform knows it now
    /// (round PC), asked each frame while Settings shows: the row follows
    /// it where it changed from the last one the platform gave, so a
    /// sign-in, a trip through Twitch or an answer of the server shows at
    /// once. `None`: the platform does not say (the world as it was made).
    fn twitch(&self) -> Option<super::options_model::TwitchRow> {
        None
    }
    /// The Twitch access row's Check (round PC): who is signed in asked of
    /// the server now.
    fn check_twitch(&self) {}
    /// A row of a section the platform adds (`World::sections`, desktop's
    /// Plugins) changed or pressed: the platform carries it out and puts
    /// the section as it is then in the model's `world.sections`, sent at
    /// once. Where it asks first (a plugin switched on), the rows stay as
    /// they were meanwhile, and its answer sends them through the feed.
    fn section_row(&self, _call: &OptionsCall, _cx: &mut Cx) {}
    /// What Troubleshooting's Diagnostics says of the build and this
    /// device, read as its dialog opens: facts, never a name, a path or
    /// an id (`ddi_platform::diagnostics`). The default knows nothing of
    /// the device.
    fn diagnostics(&self) -> ddi_platform::diagnostics::Facts {
        ddi_platform::diagnostics::Facts {
            version: env!("CARGO_PKG_VERSION").into(),
            ..Default::default()
        }
    }
    /// Opens share `id` in the game (its song select, over the options);
    /// `false` where the platform cannot, and the link opens instead.
    fn open_share(&self, _id: &str, _cx: &mut Cx) -> bool {
        false
    }
}

/// The shares dialog's listing, filled by the shell
/// ([`OptionsPlatform::list_shares`]).
pub type SharesFeed = Rc<RefCell<super::data::SharesView>>;

/// The listing in a [`SharesFeed`] changed: its dialog redraws.
pub const SHARES_CHANGED: &str = "SharesChanged";

/// The shell for an options screen on `model`; dialogs' changes come
/// back through `feed`.
pub fn shell(
    env: Env,
    model: Rc<RefCell<OptionsModel>>,
    feed: OptionsFeed,
    platform: Rc<dyn OptionsPlatform>,
) -> OptionsShell {
    // The Twitch access the platform last gave (round PC), from what the
    // model was made with: only a change of the platform's is followed,
    // never anything the model's world was given since.
    let twitch_given = RefCell::new(model.borrow().world.twitch.clone());
    Rc::new(move |call, cx| {
        if let OptionsCall::Tick = call {
            let followed = follow_twitch(&model, &platform, &twitch_given);
            let rows = tick(&env, &model, &feed, cx);
            return rows.or_else(|| followed.then(|| model.borrow().data()));
        }
        follow_hints(&model, cx);
        let data = call_with(&env, &model, &feed, &platform, call, true, cx);
        follow_hints(&model, cx);
        follow_level(&model, cx);
        data
    })
}

/// The question asked where Settings is left with the room's rules
/// changed and not applied (round ST3), among the layers.
pub const LEAVE_QUESTION: &str = "settings-room-leave";

/// Broadcast when that question was answered Discard and leave: Settings
/// leaves, nothing left to ask.
pub const LEAVE_CONFIRMED: &str = "Options.RoomLeaveConfirmed";

/// Settings left: what a find showed for the visit hidden again, the
/// sample stopped, back to the screen that opened it.
fn leave_now(model: &Rc<RefCell<OptionsModel>>, platform: &Rc<dyn OptionsPlatform>, cx: &mut Cx) {
    model.borrow_mut().end_visit();
    platform.preview(None, levels(&model.borrow()), cx);
    platform.sample(false, model.borrow().settings.volume, cx);
    platform.leave(Leave::Back, cx);
}

/// A refusal the room holds (a change of This room's it refused, now or
/// on its answer): said over Settings in the room's words, once.
fn say_refusal(env: &Env, model: &Rc<RefCell<OptionsModel>>, cx: &mut Cx) {
    let room = model.borrow().room.as_ref().map(|r| r.room.clone());
    let Some(room) = room else {
        return;
    };
    let why = room.borrow().refusal().cloned();
    if let Some(why) = why {
        super::room_dialogs::NoticeDialog::show_refusal(env.clone(), &room, &why, cx);
    }
}

/// Each frame (round PC): the Twitch access row follows the platform's
/// where it changed from the last one given (`given`); whether it did.
fn follow_twitch(
    model: &Rc<RefCell<OptionsModel>>,
    platform: &Rc<dyn OptionsPlatform>,
    given: &RefCell<super::options_model::TwitchRow>,
) -> bool {
    let Some(row) = platform.twitch() else {
        return false;
    };
    if *given.borrow() == row {
        return false;
    }
    given.replace(row.clone());
    let mut m = model.borrow_mut();
    if m.world.twitch == row {
        return false;
    }
    m.world.twitch = row;
    true
}

/// Each frame while This room shows (round ST3): a refusal said, the trip
/// through Twitch a Twitch row asked for (desktop's dialog; the web leaves
/// the page by itself), and the rows again where the room changed.
fn tick(
    env: &Env,
    model: &Rc<RefCell<OptionsModel>>,
    feed: &OptionsFeed,
    cx: &mut Cx,
) -> Option<super::data::OptionsData> {
    let room = model.borrow().room.as_ref().map(|r| r.room.clone())?;
    // The rows first: an Apply waiting for the room's answer reads a
    // refusal while the room still holds it (the notice below takes it
    // away), so a refusal that changed no rules ends the wait too.
    let changed = model.borrow_mut().room.as_mut().is_some_and(|r| r.refresh());
    // Over a dialog or a chooser, or while a step a notice must not open
    // over is up (a binding): nothing said or opened under it, held until
    // it is over (round R4: `is_current_screen` alone stays true under
    // Settings' own dialogs).
    if cx.is_current_screen() && !cx.dialog_over() && !cx.notices_wait() {
        say_refusal(env, model, cx);
        let trip = room.borrow_mut().take_twitch_trip();
        if let Some(scopes) = trip {
            let r = room.borrow();
            if let Some(link) = r.online_link()
                && link.online().borrow().platform() == crate::state::online::Platform::Desktop
            {
                let dialog = super::online_home::SignInDialog::connecting(
                    env.clone(),
                    link.online().clone(),
                    crate::state::online::Dest::Room(link.room_id().to_string()),
                    &scopes,
                    None,
                );
                drop(r);
                cx.overlay(dialog, true);
            }
        }
    }
    let rows = changed.then(|| model.borrow().data());
    // Rows made before these and not taken yet are taken after them: the
    // room's next change makes them again.
    if feed.borrow().is_some()
        && let Some(r) = model.borrow_mut().room.as_mut()
    {
        r.forget_shown();
    }
    rows
}

/// What a press of This room's (or When you host's CPU opponents') asks:
/// Apply and restart's question, the roster's dialog.
fn room_act(
    env: &Env,
    model: &Rc<RefCell<OptionsModel>>,
    feed: &OptionsFeed,
    act: super::options_room::RoomAct,
    cx: &mut Cx,
) {
    use super::options_room::RoomAct;
    match act {
        RoomAct::Done | RoomAct::Nothing => {}
        RoomAct::Restart => {
            let (m, f) = (model.clone(), feed.clone());
            let msg = ddi_l10n::msg::room::rules_restart_title();
            cx.overlay(
                ConfirmDialog::new(
                    env.clone(),
                    &msg,
                    &ddi_l10n::msg::room::rules_restart_body(),
                    &ddi_l10n::msg::room::rules_restart_confirm(),
                    Rc::new(move |cx| {
                        if let Some(room) = m.borrow_mut().room.as_mut() {
                            room.restart();
                        }
                        send(&m, &f, cx);
                    }),
                )
                .named(super::room_dialogs::RESTART_QUESTION),
                true,
            );
        }
        RoomAct::Roster { host: false } => {
            let Some((room, draft, draws)) = model
                .borrow()
                .room
                .as_ref()
                .map(|r| (r.room.clone(), r.roster_draft(), r.draws))
            else {
                return;
            };
            let draft = Rc::new(RefCell::new(draft));
            let (m, f, d) = (model.clone(), feed.clone(), draft.clone());
            let done = Rc::new(move |cx: &mut Cx| {
                if let Some(room) = m.borrow_mut().room.as_mut() {
                    room.set_roster_draft(d.borrow().clone());
                }
                send(&m, &f, cx);
            });
            cx.overlay(
                super::room_dialogs::RosterDialog::new(env.clone(), room, draft, draws, done),
                true,
            );
        }
        RoomAct::Roster { host: true } => {
            // CPU practice's roster, on a practice room of its own for
            // its limits (never one the player is in).
            let now = ddi_platform::storage::now_ms() as u64;
            let practice = Rc::new(RefCell::new(crate::state::room::RoomClient::new(now, now)));
            let kept = model.borrow().settings.host_defaults().roster;
            let most = usize::from(practice.borrow().max_cpus());
            let roster = kept
                .as_ref()
                .and_then(|v| crate::state::cpu_roster::from_kept(v, now, most))
                .unwrap_or_else(|| {
                    crate::state::cpu_roster::starting(crate::state::room::STARTING_CPUS, now)
                });
            let rules = crate::state::cpu_roster::with_roster(
                practice.borrow().state().next.rules.clone(),
                roster,
                1,
            );
            let draft = Rc::new(RefCell::new(rules));
            let (m, f, d) = (model.clone(), feed.clone(), draft.clone());
            let done = Rc::new(move |cx: &mut Cx| {
                let roster = crate::state::cpu_roster::roster_of(&d.borrow(), 1);
                {
                    let mut model = m.borrow_mut();
                    let mut defaults = model.settings.host_defaults();
                    defaults.roster = Some(crate::state::cpu_roster::kept(&roster));
                    model.settings.set_host_defaults(defaults);
                    if !model.transient {
                        model.settings.save();
                    }
                }
                send(&m, &f, cx);
            });
            cx.overlay(
                super::room_dialogs::RosterDialog::new(env.clone(), practice, draft, now, done),
                true,
            );
        }
    }
}

/// The rows, now, to the screen from a dialog.
fn send(model: &Rc<RefCell<OptionsModel>>, feed: &OptionsFeed, cx: &mut Cx) {
    follow_hints(model, cx);
    follow_level(model, cx);
    *feed.borrow_mut() = Some(model.borrow().data());
    cx.broadcast(Message::new(OPTIONS_CHANGED));
}

/// The UI's menus follow the controller bindings and styles as edited (a
/// bind, a style, a reset: a new Back works at once), and the rows' help
/// follows the UI's hints.
fn follow_hints(model: &Rc<RefCell<OptionsModel>>, cx: &mut Cx) {
    let mut m = model.borrow_mut();
    let (controls, styles) = (&m.settings.controls, &m.settings.controller_styles);
    if cx.hints().controls() != controls || cx.hints().styles() != styles {
        cx.set_controls(controls.clone(), styles.clone());
    }
    if *m.world.hints != *cx.hints() {
        m.world.hints = cx.hints_rc();
    }
}

/// The messages follow the level as it changed (Show advanced options,
/// its More item, a section's Show, a reset of the settings: the plain
/// wordings at Basic, the Advanced ones at Advanced;
/// plan `ui-levels`, stage 2), and every screen is built again
/// in them, as for a change of language (the rows themselves are made at
/// their level, `OptionsModel::data_at`).
fn follow_level(model: &Rc<RefCell<OptionsModel>>, cx: &mut Cx) {
    let m = model.borrow();
    let advanced = m.settings.level == crate::state::settings::Level::Advanced;
    if !m.transient && ddi_l10n::advanced() != advanced {
        ddi_l10n::set_advanced(advanced);
        cx.rebuild_screens();
    }
}

/// The connected controllers with a standard mapping, by id.
fn standard_pads(m: &OptionsModel) -> Vec<String> {
    m.world
        .connected
        .iter()
        .filter(|p| p.standard)
        .map(|p| p.id.clone())
        .collect()
}

fn call_with(
    env: &Env,
    model: &Rc<RefCell<OptionsModel>>,
    feed: &OptionsFeed,
    platform: &Rc<dyn OptionsPlatform>,
    call: OptionsCall,
    rows: bool,
    cx: &mut Cx,
) -> Option<super::data::OptionsData> {
    // The rows after the call, where they are shown again and `rows` asks
    // for them.
    let data = |m: &OptionsModel| rows.then(|| m.data());
    // A row of the platform's own section.
    let owned = match &call {
        OptionsCall::Change { id, .. } | OptionsCall::Action { id, .. } => {
            model.borrow().world.has_row(id)
        }
        OptionsCall::Leave
        | OptionsCall::Choose { .. }
        | OptionsCall::Index
        | OptionsCall::Reveal { .. }
        | OptionsCall::Tick => false,
    };
    if owned {
        platform.section_row(&call, cx);
        return data(&model.borrow());
    }
    // This room's rows: the room's answer said where it refused.
    if let OptionsCall::Change { id, .. } | OptionsCall::Action { id, .. } = &call
        && id.starts_with(super::options_room::PREFIX)
    {
        let id = id.clone();
        let data = match call {
            OptionsCall::Change { id, index } => {
                model.borrow_mut().change(&id, index);
                data(&model.borrow())
            }
            OptionsCall::Action { button, .. } => {
                let act = model.borrow_mut().action(&id, button);
                if let Act::Room(act) = act {
                    room_act(env, model, feed, act, cx);
                }
                data(&model.borrow())
            }
            _ => None,
        };
        say_refusal(env, model, cx);
        return data;
    }
    let act = match call {
        OptionsCall::Change { id, index } => {
            let effect = model.borrow_mut().change(&id, index);
            // "Twitch chat in rooms" turned on without the chat's scope:
            // the trip through Twitch first (round TW3), the setting made
            // once it is there, "nothing changed" when it is not.
            if let Some(level) = crate::state::twitch::take_chat_trip() {
                let (model, feed) = (model.clone(), feed.clone());
                let done: ConnectDone = Rc::new(move |connected, cx| {
                    {
                        let mut m = model.borrow_mut();
                        if connected {
                            m.settings.twitch_chat = level;
                            if !m.transient {
                                m.settings.save();
                            }
                            m.notice = ddi_l10n::msg::room::twitch_chat_on().into();
                        } else {
                            m.notice = ddi_l10n::msg::room::twitch_not_connected().into();
                        }
                    }
                    send(&model, &feed, cx);
                });
                platform.connect_twitch_chat(level, done, cx);
            }
            // Nothing changed: nothing to show again.
            let effect = effect?;
            if effect == Effect::Volume {
                let (volume, ready) = {
                    let m = model.borrow();
                    (m.settings.volume, m.world.sample == Sample::Ready)
                };
                platform.volume(volume);
                // The sample plays as the volume changes (from a key, a
                // pad or a tap: inside the gesture; a drag's moves are
                // not one, and it starts at the release).
                if ready && cx.in_gesture() && platform.sample(true, volume, cx) {
                    model.borrow_mut().world.sample = Sample::Playing;
                }
            }
            if effect == Effect::Announce {
                let (key, volume, share) = {
                    let s = &model.borrow().settings;
                    (s.voice().map(str::to_string), s.volume, s.announcer_volume)
                };
                // From a key, a pad or a tap (a drag's moves are no
                // gesture; its release is).
                if let Some(key) = key
                    && cx.in_gesture()
                {
                    platform.announce(&key, volume, share, cx);
                }
            }
            if effect == Effect::Language {
                // The screens speak it from here: each built again, these
                // rows with them (the data below is made in it).
                ddi_l10n::unforce();
                model.borrow().settings.choose_language();
                cx.rebuild_screens();
            }
            platform.changed(&model.borrow());
            if effect == Effect::Motion {
                platform.motion(&model.borrow());
            }
            return data(&model.borrow());
        }
        // The find field's rows, made once it is typed into.
        OptionsCall::Index => {
            return rows.then(|| super::data::OptionsData {
                index: Some(model.borrow().index()),
                ..Default::default()
            });
        }
        // A find's Advanced result opened at Basic: shown for the visit.
        OptionsCall::Reveal { id } => {
            model.borrow_mut().reveal(&id);
            return data(&model.borrow());
        }
        OptionsCall::Leave => {
            // The room's rules changed and not applied: asked first
            // (round ST3).
            let pending = model.borrow().room_pending();
            if pending > 0 {
                let m = model.clone();
                cx.overlay(
                    ConfirmDialog::new(
                        env.clone(),
                        &ddi_l10n::msg::options::room_leave_title(),
                        &ddi_l10n::msg::options::room_leave_body(pending),
                        &ddi_l10n::msg::options::room_leave_confirm(),
                        Rc::new(move |cx| {
                            if let Some(room) = m.borrow_mut().room.as_mut() {
                                room.discard();
                            }
                            // Settings leaves once the question has gone.
                            cx.broadcast(Message::new(LEAVE_CONFIRMED));
                        }),
                    )
                    .named(LEAVE_QUESTION),
                    true,
                );
                return None;
            }
            leave_now(model, platform, cx);
            return None;
        }
        OptionsCall::Tick => return None,
        OptionsCall::Choose { id, area } => {
            // Its chooser of pictures, its On/Off tiles or its dial (round
            // ST4); a row without pictures its choices as plain tiles of
            // words (round ST2's interim chooser).
            platform.choosing(&id);
            let entry = super::options_choosers::entry(&model.borrow(), &id);
            match entry {
                Some(super::options_choosers::Entry::Tiles(spec)) => {
                    let host = chooser_host(env, model, feed, platform, &id);
                    let dialog =
                        super::chooser::ChooserDialog::new(env.clone(), spec, area.0.get(), host)
                            .following(area);
                    // Its focused tile's sound, inside the press that
                    // opened it.
                    dialog.sound_now(cx);
                    cx.overlay(dialog, true);
                }
                Some(super::options_choosers::Entry::Dial(spec)) => {
                    let host = dial_host(env, model, feed, platform, &id, spec.hear, cx);
                    cx.overlay(
                        super::dial::DialDialog::new(env.clone(), spec, area.0.get(), host)
                            .following(area),
                        true,
                    );
                }
                None => {}
            }
            return None;
        }
        OptionsCall::Action { id, button } => model.borrow_mut().action(&id, button),
    };
    match act {
        Act::Done => return data(&model.borrow()),
        Act::Room(act) => {
            room_act(env, model, feed, act, cx);
            return data(&model.borrow());
        }
        Act::Nothing => {}
        Act::CheckTwitch => {
            platform.check_twitch();
            return data(&model.borrow());
        }
        Act::Calibrate | Act::Demo { .. } | Act::Studio | Act::Experimental => {
            let volume = model.borrow().settings.volume;
            platform.preview(None, levels(&model.borrow()), cx);
            platform.sample(false, volume, cx);
            if model.borrow().world.sample != Sample::None {
                model.borrow_mut().world.sample = Sample::Ready;
            }
            platform.leave(
                match act {
                    Act::Demo { gl } => Leave::Demo { gl },
                    Act::Studio => Leave::Studio,
                    Act::Experimental => Leave::Experimental,
                    _ => Leave::Calibrate,
                },
                cx,
            );
        }
        Act::Export => platform.export(),
        Act::Diagnostics => {
            let report = {
                let m = model.borrow();
                super::options_diagnostics::report(
                    &m.settings,
                    &m.world.connected,
                    platform.diagnostics(),
                    &super::calibration::in_use(),
                )
            };
            cx.overlay(
                super::options_diagnostics::dialog(env.clone(), report),
                true,
            );
        }
        Act::Privacy => cx.request(crate::UiRequest::OpenUrl(super::credits::privacy_url())),
        Act::Terms => cx.request(crate::UiRequest::OpenUrl(super::credits::terms_url())),
        Act::Rejudge => {
            let rules = model.borrow().settings.rules();
            platform.rejudge(&rules);
            return data(&model.borrow());
        }
        Act::ImportPlays => platform.import_plays(cx),
        Act::AddFolder => platform.add_folder(cx),
        Act::RemoveFolder(i) => platform.remove_folder(i),
        Act::Rescan => platform.rescan(),
        Act::Sample => {
            let (playing, volume) = {
                let m = model.borrow();
                (m.world.sample == Sample::Playing, m.settings.volume)
            };
            let now = platform.sample(!playing, volume, cx);
            let mut m = model.borrow_mut();
            if m.world.sample != Sample::None {
                m.world.sample = if now { Sample::Playing } else { Sample::Ready };
            }
            return data(&m);
        }
        Act::Bind(device) => {
            let (layout, controls, standard) = {
                let m = model.borrow();
                let standard = standard_pads(&m);
                (m.bind_layout.clone(), m.settings.controls.clone(), standard)
            };
            // A controller bound from its row may hold something already.
            let held = match &device {
                Some(DeviceId::Gamepad(id)) => platform.held(id),
                _ => HashSet::new(),
            };
            let flow = BindFlow::new(device, &layout, controls, standard, held);
            let names = {
                let m = model.borrow();
                let ids = m.pads().into_iter().map(|(id, _, _)| id);
                ids.zip(m.pad_names().into_iter().map(String::from))
                    .collect()
            };
            let (m, f) = (model.clone(), feed.clone());
            cx.overlay(
                BindDialog::new(
                    env.clone(),
                    flow,
                    &super::data::style_name(&layout.id, &layout.name),
                    Rc::new(move |bound, cx| {
                        m.borrow_mut().bound(bound);
                        send(&m, &f, cx);
                    }),
                )
                .with_pad_names(names),
                true,
            );
        }
        Act::PadDetails(details) => {
            cx.overlay(
                super::options_pad_details::dialog(env.clone(), *details),
                true,
            );
        }
        Act::AddKey(lane) => {
            let name = super::data::lane_name(&model.borrow().bind_layout, lane);
            let (controls, standard) = {
                let m = model.borrow();
                (m.settings.controls.clone(), standard_pads(&m))
            };
            let (m, f) = (model.clone(), feed.clone());
            cx.overlay(
                KeyDialog::new(
                    env.clone(),
                    &name,
                    Rc::new(move |code, cx| {
                        m.borrow_mut().add_key(lane, &code);
                        send(&m, &f, cx);
                    }),
                )
                .with_pads(controls, standard),
                true,
            );
        }
        Act::AddButton { id, lane } => {
            let (name, controls, standard) = {
                let m = model.borrow();
                let name = super::data::lane_name(&m.bind_layout, lane);
                (name, m.settings.controls.clone(), standard_pads(&m))
            };
            let (m, f, pad) = (model.clone(), feed.clone(), id.clone());
            cx.overlay(
                KeyDialog::for_pad(
                    env.clone(),
                    &name,
                    &id,
                    controls,
                    standard,
                    Rc::new(move |control, cx| {
                        m.borrow_mut().add_pad_control(&pad, lane, &control);
                        send(&m, &f, cx);
                    }),
                ),
                true,
            );
        }
        Act::ShareToken => {
            let token = model.borrow().settings.share_token.clone();
            let (m, f) = (model.clone(), feed.clone());
            cx.overlay(
                super::options_dialogs::TokenDialog::new(
                    env.clone(),
                    &token,
                    Rc::new(move |token, cx| {
                        m.borrow_mut().set_share_token(token);
                        send(&m, &f, cx);
                    }),
                ),
                true,
            );
        }
        Act::ListShares => {
            let into: SharesFeed = Rc::default();
            platform.list_shares(into.clone());
            let (p, o) = (platform.clone(), platform.clone());
            cx.overlay(
                super::options_dialogs::SharesDialog::new(
                    env.clone(),
                    into.clone(),
                    Rc::new(move |id| p.delete_share(id, into.clone())),
                    Rc::new(move |id, cx| o.open_share(id, cx)),
                ),
                true,
            );
        }
        Act::Confirm(reset) => {
            let (title, body, yes) = reset.texts(&model.borrow());
            let (m, f, p) = (model.clone(), feed.clone(), platform.clone());
            let history = reset == Reset::History;
            let dialog = ConfirmDialog::new(
                env.clone(),
                &title,
                &body,
                &yes,
                Rc::new(move |cx| {
                    // A shell's section's rows are the shell's to put back.
                    let shells = match &reset {
                        Reset::Advanced(section) => m.borrow().shell_changes(section),
                        _ => Vec::new(),
                    };
                    m.borrow_mut().reset(&reset);
                    for (id, index) in shells {
                        p.section_row(&OptionsCall::Change { id, index }, cx);
                    }
                    {
                        let model = m.borrow();
                        p.volume(model.settings.volume);
                        p.changed(&model);
                        p.motion(&model);
                    }
                    p.remove(&reset);
                    // What the screens say went back with the settings (the
                    // language, the level's words): each built again.
                    if matches!(reset, Reset::Settings | Reset::Everything) {
                        cx.rebuild_screens();
                    }
                    send(&m, &f, cx);
                }),
            );
            // The history: its export offered first.
            let dialog = if history {
                let p = platform.clone();
                dialog.with_extra(
                    &ddi_l10n::msg::options::confirm_history_export(),
                    Rc::new(move |_cx| p.export()),
                )
            } else {
                dialog
            };
            cx.overlay(dialog, true);
        }
    }
    None
}

/// A chooser's host over Options' `model`: a pick made as its row would
/// make it, its rows sent to Options, and the chooser's content made
/// again after one (a chooser of two strips stays open).
fn chooser_host(
    env: &Env,
    model: &Rc<RefCell<OptionsModel>>,
    feed: &OptionsFeed,
    platform: &Rc<dyn OptionsPlatform>,
    id: &str,
) -> super::chooser::Host {
    let (env, m, f, p) = (env.clone(), model.clone(), feed.clone(), platform.clone());
    let pick = Rc::new(move |id: &str, index: usize, cx: &mut Cx| {
        let call = OptionsCall::Change {
            id: id.to_string(),
            index,
        };
        follow_hints(&m, cx);
        // Its rows are sent below, as they are once it is shown.
        call_with(&env, &m, &f, &p, call, false, cx);
        // Shown as it is now (a pick of the value chosen changes nothing).
        p.changed(&m.borrow());
        send(&m, &f, cx);
    });
    let (m, row) = (model.clone(), id.to_string());
    let respec = Rc::new(move || match super::options_choosers::entry(&m.borrow(), &row) {
        Some(super::options_choosers::Entry::Tiles(spec)) => Some(spec),
        _ => None,
    });
    let sound = tile_sound(model, platform, id);
    // Its live tiles follow the second of the sound heard (round PX-D).
    let clock: Option<super::chooser::ClockFn> = sound
        .as_ref()
        .map(|_| Rc::new(super::options_sounds::clock) as _);
    super::chooser::Host {
        pick,
        respec,
        sound,
        clock,
    }
}

/// The levels a preview plays at on `model`'s settings: the game's Volume
/// and the announcer's share of it.
fn levels(model: &OptionsModel) -> crate::state::sound_preview::Levels {
    crate::state::sound_preview::Levels {
        volume: model.settings.volume,
        voice: model.settings.announcer_volume,
    }
}

/// What a chooser of row `id` plays while a tile shows (round PX-B): the
/// focused tile's scene ([`super::options_sounds::scene_for`], by its
/// row and value; an announcer's parameter's, round LR) at the settings' levels, started when it opens and as
/// the focus moves (inside those presses), stopped as it closes; `None`
/// where no tile of the row has a scene.
pub(super) fn tile_sound(
    model: &Rc<RefCell<OptionsModel>>,
    platform: &Rc<dyn OptionsPlatform>,
    id: &str,
) -> Option<super::chooser::SoundFn> {
    if !super::options_sounds::has_scenes(id)
        && !super::options_sounds::param_has_sound(&model.borrow(), id)
        && !super::options_sounds::tag_has_sound(&model.borrow(), id)
    {
        return None;
    }
    let (m, p) = (model.clone(), platform.clone());
    let playing = Rc::new(std::cell::Cell::new(false));
    Some(Rc::new(move |tile: Option<(&str, usize)>, cx: &mut Cx| {
        let levels = levels(&m.borrow());
        let scene = tile.and_then(|(row, value)| super::options_sounds::scene_for(&m.borrow(), row, value));
        match scene {
            Some(scene) => playing.set(p.preview(Some(&scene), levels, cx)),
            None => {
                if playing.replace(false) {
                    p.preview(None, levels, cx);
                }
            }
        }
    }))
}

/// A dial's host over Settings' `model` (round ST4): its value kept as
/// its row would keep it (as a chooser's pick), and where its picture is
/// heard the volumes' preview (round PX-B, plan `ui-levels`,
/// section 27): the music with the announcer over it
/// ([`crate::state::sound_preview::mix`]), started here, inside the press
/// that opened the dial, at the levels stored; each value shown is the
/// level it plays at (Volume's the game's Volume, Announcer volume's the
/// voice's share), the dial's own number and nothing stored; as the dial
/// closes the preview stops and the platform's volume is put back to the
/// setting (the value kept, or the one it opened with).
fn dial_host(
    env: &Env,
    model: &Rc<RefCell<OptionsModel>>,
    feed: &OptionsFeed,
    platform: &Rc<dyn OptionsPlatform>,
    id: &str,
    hear: super::dial::Hear,
    cx: &mut Cx,
) -> super::dial::DialHost {
    let pick = chooser_host(env, model, feed, platform, id).pick;
    // A known device's Forget (round PX-D): its action row's, which is
    // no row of its own any more.
    let act = super::options_dials::forget_of(id).map(|forget| {
        let (m, f) = (model.clone(), feed.clone());
        let act: Rc<dyn Fn(&mut Cx)> = Rc::new(move |cx: &mut Cx| {
            m.borrow_mut().action(&forget, 0);
            send(&m, &f, cx);
        });
        act
    });
    if hear == super::dial::Hear::Nothing {
        return super::dial::DialHost { pick, hear: None, act };
    }
    let opened = levels(&model.borrow());
    // A song sample playing gives way to the preview.
    if model.borrow().world.sample == Sample::Playing {
        platform.sample(false, opened.volume, cx);
        model.borrow_mut().world.sample = Sample::Ready;
        send(model, feed, cx);
    }
    // Started now, inside the press (a browser starts sound only there).
    let scene = crate::state::sound_preview::mix();
    platform.preview(Some(&scene), opened, cx);
    let (m, p) = (model.clone(), platform.clone());
    let hear: super::dial::HearFn = Rc::new(move |value: Option<usize>, cx: &mut Cx| match value {
        Some(i) => {
            let shown = crate::state::settings::slider_to_volume(i as f32 / 100.0);
            let mut levels = levels(&m.borrow());
            match hear {
                super::dial::Hear::Volume => levels.volume = shown,
                _ => levels.voice = shown,
            }
            p.volume(levels.volume);
            p.preview_levels(levels);
        }
        None => {
            // The value kept (or not): the volume as it is stored.
            let levels = levels(&m.borrow());
            p.preview(None, levels, cx);
            p.volume(levels.volume);
        }
    });
    super::dial::DialHost {
        pick,
        hear: Some(hear),
        act,
    }
}

/// What Settings' cards show of each row's current choice (round ST2): its
/// chooser's tile for it, made from the rows shown
/// (`super::options_choosers::current_in`); an On/Off row's drawing and a
/// dial's picture (round ST4).
pub fn pictures(model: Rc<RefCell<OptionsModel>>) -> super::options::PicturesFn {
    Rc::new(move |id, sections| super::options_choosers::card(&model.borrow(), id, sections))
}

/// The experimental settings screen's store over Options' `model`, for a
/// shell that opens the screen over Options (desktop's stack): a change
/// made there is the model's, kept, and Options' rows put in `feed`
/// (the screen broadcasts [`OPTIONS_CHANGED`] after it), so that Options
/// shows it on the way back and its next change does not undo it.
pub fn experimental_store(
    model: Rc<RefCell<OptionsModel>>,
    feed: OptionsFeed,
) -> super::experimental::Store {
    Rc::new(move |edit| {
        let mut m = model.borrow_mut();
        let before = m.settings.clone();
        edit(&mut m.settings);
        if m.settings != before && !m.transient {
            m.settings.save();
        }
        *feed.borrow_mut() = Some(m.data());
        m.settings.clone()
    })
}
