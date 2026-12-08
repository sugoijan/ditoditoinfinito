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
    /// The generated tiles wait for their music (`crate::chooser_music`).
    static MUSIC_WANTED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The scenes' backdrops wait for their song's picture.
    static PICTURE_WANTED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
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
                        web_sys::console::warn_1(&format!("scene lyrics: no text: {e}").into());
                        Text::Never
                    }
                }
            }));
            // The scenes' dancing hand prepares a slice of each frame by
            // the page's clock (round PX-C).
            stills.set_host_clock(std::rc::Rc::new(crate::web::clock::PerformanceClock::seconds()));
            *slot = Some((gfx.generation, stills));
        }
        let (_, stills) = slot.as_mut().expect("made above");
        f(stills)
    })
}

/// Gives the painter each still drawn as its source's image.
fn register(gfx: &Gfx, drawn: Vec<(String, wgpu::Texture)>) {
    if drawn.is_empty() {
        return;
    }
    crate::web::screen::with_painter(gfx, |p| {
        for (source, texture) in &drawn {
            p.set_external_image(&gfx.device, source, Some(texture));
        }
    });
}

/// A frame of the stills ([`Stills::frame`]): what a chooser asked for
/// since the last (`inbox`; those drawn before shown at once), a chooser
/// gone however it went (its page navigated away, a `surface` closing it)
/// given up, then the next still's skin readied and, once in, the still
/// drawn into `encoder`, and the live tiles.
pub(crate) fn frame(gfx: &Gfx, encoder: &mut wgpu::CommandEncoder, inbox: &mut StillsInbox) {
    let drawn = with(gfx, |s| {
        let drawn = s.frame(
            inbox,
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
        );
        // The Generated background's tiles' music, made once a session
        // (`crate::chooser_music`), handed over once in.
        if s.wants_music() {
            MUSIC_WANTED.set(true);
        }
        if MUSIC_WANTED.get()
            && let Some(music) = crate::chooser_music::music()
        {
            s.set_music(music);
            MUSIC_WANTED.set(false);
        }
        // The scenes' song picture (round PX-C), the same way.
        if s.wants_picture() {
            PICTURE_WANTED.set(true);
        }
        if PICTURE_WANTED.get()
            && let Some(picture) = crate::chooser_music::picture()
        {
            s.set_picture(picture);
            PICTURE_WANTED.set(false);
        }
        drawn
    });
    register(gfx, drawn);
}

/// The scenes' hands prepared this session (round PX-C): each one's
/// readiness, the seconds its preparation took and the most a frame gave
/// it, why it cannot show (`__DDI_DEBUG.ui.sceneHands`).
pub(crate) fn hands() -> Vec<(bool, f64, f64, Option<String>)> {
    SLOT.with(|slot| slot.borrow().as_ref().map(|(_, s)| s.hands_report()).unwrap_or_default())
}

/// Whether stills wait to be drawn.
pub(crate) fn pending() -> bool {
    SLOT.with(|slot| slot.borrow().as_ref().is_some_and(|(_, s)| s.pending()))
}
