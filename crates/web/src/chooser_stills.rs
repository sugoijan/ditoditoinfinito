//! A chooser's stills on the web (`ddi_shell::stills`, `docs/plans/
//! ui-levels.md`, stage 5): one field preview of their own for the app,
//! made with the first still on the device of the time (and again on a
//! new one), its skins loaded in tasks as Options' preview loads them,
//! each still given to the painter as the image of its tile's source.
//! Outlives the pages: kept for the session, so a chooser opened again
//! shows its tiles at once.

use std::cell::RefCell;

use ddi_shell::stills::Stills;
use ddi_ui::screens::chooser::StillsInbox;

use crate::field_preview::Load;
use crate::web::gfx::Gfx;

thread_local! {
    /// The stills and the device they were drawn on.
    static SLOT: RefCell<Option<(u64, Stills<Load>)>> = const { RefCell::new(None) };
}

/// The stills on `gfx`'s device: made again where they were on another.
fn with<T>(gfx: &Gfx, f: impl FnOnce(&mut Stills<Load>) -> T) -> T {
    SLOT.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.as_ref().is_none_or(|(g, _)| *g != gfx.generation) {
            // Settings' pictures' emotes (round EM), once a session.
            ddi_shell::picture_emotes::install(Box::new(crate::picture_emotes::WebPictureIo));
            let mut stills = Stills::default();
            // A scene's lyrics (round PX-A), drawn as a play's are.
            let gl = gfx.is_gl();
            stills.set_text(Box::new(move || {
                use ddi_shell::stills::Text;
                match crate::web::text::CanvasRasterizer::new(gl) {
                    Ok(r) => Text::Ready(Box::new(r)),
                    // Never on this page: the pictures drawn without their
                    // words rather than wait for ever (code review 3).
                    Err(e) => {
                        ddi_log::warn!(
                            target: "ddi::screen",
                            error = %ddi_session::said::js_error(&e),
                            "Settings' scenes have no text for their lyrics"
                        );
                        Text::Never
                    }
                }
            }));
            // The scenes' dancing hand prepares a slice of each frame by
            // the page's clock (round PX-C).
            stills.set_host_clock(std::rc::Rc::new(crate::web::clock::PerformanceClock::seconds()));
            // The Generated background's tiles' music and the scenes' song
            // picture, made once a session (`crate::chooser_music`).
            stills.set_sources(ddi_shell::stills::Sources {
                music: Box::new(crate::chooser_music::music),
                picture: Box::new(crate::chooser_music::picture),
            });
            *slot = Some((gfx.generation, stills));
        }
        let (_, stills) = slot.as_mut().expect("made above");
        f(stills)
    })
}

/// Gives the painter each still drawn as its source's image.
fn register(gfx: &Gfx, drawn: Vec<(String, Option<wgpu::Texture>)>) {
    if drawn.is_empty() {
        return;
    }
    // Those past the budget let go (round PL: `None`).
    crate::web::screen::with_painter(gfx, |p| {
        for (source, texture) in &drawn {
            p.set_external_image(&gfx.device, source, texture.as_ref());
        }
    });
}

/// A frame of the stills ([`Stills::frame`]): what a chooser asked for
/// since the last (`inbox`; those drawn before shown at once), a chooser
/// gone however it went (its page navigated away, a `surface` closing it)
/// given up, then the next still's skin readied and, once in, the still
/// drawn into `encoder`, and the live tiles.
pub(crate) fn frame(gfx: &Gfx, encoder: &mut wgpu::CommandEncoder, inbox: &mut StillsInbox, scale: f32) {
    let drawn = with(gfx, |s| {
        s.frame_held(
            inbox,
            scale,
            &gfx.device,
            &gfx.queue,
            encoder,
            gfx.float_format(),
            |key, layout, env| Load::start(key, layout, env, || {}),
            // Its textures put on a few a frame (round PX-C), each image
            // closed once the frame that copied it is submitted.
            |prepared| {
                let images = prepared.images.into_iter().map(|i| i.map(crate::stage::Kept));
                let mut staged = ddi_shell::stage::StagedSkin::new(
                    prepared.play,
                    images,
                    Box::new(|k: crate::stage::Kept| {
                        crate::web::screen::close_after_submit(std::iter::once(k.0));
                    }),
                );
                Box::new(move |preview, device, queue, budget| staged.step(preview, device, queue, budget))
            },
        )
    });
    register(gfx, drawn);
}

/// Those of the stills `inbox` holds kept already, given the painter at
/// once ([`Stills::give_kept`]): whether any was.
pub(crate) fn give_kept(gfx: &Gfx, inbox: &StillsInbox) -> bool {
    let Some(wanted) = inbox.wanted() else {
        return false;
    };
    let given = with(gfx, |s| s.give_kept(wanted));
    let any = !given.is_empty();
    register(gfx, given.into_iter().map(|(s, t)| (s, Some(t))).collect());
    any
}

/// The scenes' hands prepared this session (round PX-C): each one's
/// readiness, the seconds its preparation took and the most a frame gave
/// it, why it cannot show (`__DDI_DEBUG.ui.sceneHands`).
pub(crate) fn hands() -> Vec<(bool, f64, f64, Option<String>)> {
    SLOT.with(|slot| slot.borrow().as_ref().map(|(_, s)| s.hands_report()).unwrap_or_default())
}

/// A frame's work, in seconds, told the stills once the frame is done
/// ([`Stills::frame_took`]: drawing ahead charged what WebGL ran past its
/// own measure).
pub(crate) fn frame_took(work: f64) {
    SLOT.with(|slot| {
        if let Some((_, s)) = slot.borrow_mut().as_mut() {
            s.frame_took(work);
        }
    });
}

/// The stills kept, their bytes and the sources the painter holds one
/// of them for (round PL, `__DDI_DEBUG.ui.stills`).
pub(crate) fn held() -> (usize, u64, usize) {
    SLOT.with(|slot| slot.borrow().as_ref().map(|(_, s)| s.held()).unwrap_or_default())
}

/// Whether stills wait to be drawn, or are drawn ahead.
pub(crate) fn pending() -> bool {
    SLOT.with(|slot| {
        slot.borrow()
            .as_ref()
            .is_some_and(|(_, s)| s.pending() || s.ahead_wants_frames())
    })
}

/// The stills left to draw ahead and whether drawing ahead is open
/// (round PL, `__DDI_DEBUG.ui.stills`).
pub(crate) fn ahead() -> (usize, bool, [bool; 3]) {
    let left = SLOT.with(|slot| slot.borrow().as_ref().map_or(0, |(_, s)| s.ahead_left()));
    AHEAD.with_borrow(|a| (left, a.open, [a.gates, a.screens, a.off.unwrap_or(false)]))
}

/// Drawing Settings' pictures ahead, as the web follows it (round PL).
#[derive(Default)]
struct Ahead {
    /// The device it was planned on; open last frame; the screens let it
    /// then; the switch off (read as the screens' answer changes); what
    /// the list was made from.
    generation: u64,
    open: bool,
    screens: bool,
    off: Option<bool>,
    key: Option<u64>,
    /// The screen's size and scale the list was last looked at for
    /// while open (code review 4: a resize or a change of scale makes
    /// it again, no input coming with it).
    viewport: Option<[f32; 4]>,
    /// The shell's gates last frame (the debug state's).
    gates: bool,
}

thread_local! {
    static AHEAD: RefCell<Ahead> = RefCell::new(Ahead::default());
    /// Memory is tight on this device ([`small`]), read once.
    static SMALL: std::cell::OnceCell<bool> = const { std::cell::OnceCell::new() };
}

/// The most memory, in gigabytes, `navigator.deviceMemory` says a device
/// has where it is taken as tight (round PL): Chrome rounds it to 0.25,
/// 0.5, 1, 2, 4 or 8; at 2 or less a phone's or a small tablet's.
const SMALL_MEMORY_GB: f64 = 2.0;

/// Whether memory is tight here (round PL): the signals a phone's room
/// songs' default reads (`crate::app`'s: the browser asks to save data,
/// or the screen's short side is under 600 CSS pixels), or
/// `navigator.deviceMemory` at [`SMALL_MEMORY_GB`] or less where the
/// browser gives it. There Settings' pictures are drawn ahead only while
/// Settings shows (its home and the section looked at), never from the
/// start menu or song select, and kept to the smaller budget
/// (`ddi_shell::stills::KEPT_BYTES_SMALL`).
pub(crate) fn small() -> bool {
    SMALL.with(|s| {
        *s.get_or_init(|| {
            let memory = web_sys::window()
                .and_then(|w| js_sys::Reflect::get(&w.navigator(), &"deviceMemory".into()).ok())
                .and_then(|v| v.as_f64())
                .is_some_and(|gb| gb <= SMALL_MEMORY_GB);
            memory || crate::app::phone_or_saving()
        })
    })
}

/// Drawing ahead this frame (round PL, round PA2, `docs/plans/ui-levels.md`
/// section 45): open where `gates` hold (the page shown, the loader gone,
/// no room's stage due, on the play's route only in its own screens), no
/// gameplay shows (`play`, or a screen's, [`ddi_ui::Ahead::Play`]: the
/// skin drawing ahead readied let go) and the screens let it
/// ([`ddi_ui::Ui::ahead`]), the experimental switch on; where memory is
/// tight ([`small`]), only while Settings shows. Its list made from the
/// options' model as it opens where what it is made from changed.
pub(crate) fn follow_ahead(gfx: &Gfx, ui: &mut ddi_ui::Ui, env: &ddi_ui::screens::Env, gates: bool, play: bool) {
    use ddi_ui::screens::options::ahead;
    let small = small();
    let gates = gates && (!small || ui.settings_shown());
    let now = ui.ahead();
    let play = play || now == ddi_ui::Ahead::Play;
    let screens = now == ddi_ui::Ahead::Open;
    AHEAD.with_borrow_mut(|a| {
        if a.generation != gfx.generation {
            *a = Ahead {
                generation: gfx.generation,
                ..Ahead::default()
            };
        }
        if a.off.is_none() || screens != a.screens {
            a.off = Some(ddi_ui::state::settings::Settings::load().stills_ahead_off);
            a.screens = screens;
        }
        let off = a.off.unwrap_or(false);
        let open = gates && !play && screens && !off;
        let vp = ui.viewport();
        let viewport = Some([vp.screen.width, vp.screen.height, vp.scale, vp.ratio]);
        with(gfx, |s| {
            s.set_small(small);
            s.set_play(play);
            if open && (!a.open || a.viewport != viewport) {
                a.viewport = viewport;
                let settings = ddi_ui::state::settings::Settings::load();
                let skins = crate::noteskins::choices_cached().map_or(0, |c| c.skins.len());
                let system = ddi_ui::screens::options_model::SystemMotion::Known(crate::web::display::system_reduced());
                let key = ahead::key(&settings, ui.viewport(), skins) ^ ddi_shell::stills::ahead_inputs(&system);
                if a.key != Some(key) {
                    let model = ahead_model(settings);
                    let plan = ahead::plan(env, &model, ui.viewport(), small);
                    let stills: Vec<_> = plan.into_iter().map(|p| p.still).collect();
                    s.set_ahead(&stills);
                    a.key = Some(key);
                }
            }
            if off && a.key.take().is_some() {
                s.set_ahead(&[]);
            }
            s.set_ahead_open(open);
        });
        a.open = open;
        a.gates = gates;
        ui.set_ahead_wanted(gates && !play && !off);
    });
}

/// Whether a room kept this session has a stage due for the player
/// (round PL: nothing is drawn ahead meanwhile); none made for the asking.
pub(crate) fn room_due() -> bool {
    let due = |r: Option<ddi_ui::state::room::SharedRoom>| {
        r.is_some_and(|r| r.try_borrow().is_ok_and(|c| c.stage_due().is_some()))
    };
    due(crate::online::kept_room()) || due(crate::room::kept_last_room())
}

/// The options' model Settings' pictures are drawn ahead from: the
/// settings over the skins read last (the boot's preload reads them),
/// the bundled ones and the player's chosen alone, nothing fetched for
/// it.
fn ahead_model(
    settings: ddi_ui::state::settings::Settings,
) -> std::rc::Rc<RefCell<ddi_ui::screens::options_model::OptionsModel>> {
    use ddi_ui::screens::options_model::{OptionsModel, SystemMotion, World};
    let world = World {
        system_motion: SystemMotion::Known(crate::web::display::system_reduced()),
        ..World::default()
    };
    // The bundled skins and the player's own alone (code review 4): never
    // an imported skin they did not choose.
    let skins = crate::noteskins::choices_cached()
        .map(|c| ddi_ui::screens::options::ahead::skins(&c.skins, &settings));
    let mut model = OptionsModel::new(settings, world);
    if let (Some(c), Some(skins)) = (crate::noteskins::choices_cached(), skins) {
        model.set_noteskins(skins, c.default_lua_off.is_some(), c.complete);
        model.set_skin_parameters(c.parameters.clone());
    }
    std::rc::Rc::new(RefCell::new(model))
}
