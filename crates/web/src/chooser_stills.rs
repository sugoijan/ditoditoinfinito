//! A chooser's stills on the web (`ddi_shell::stills`, `docs/plans/
//! ui-levels.md`, stage 5): one field preview of their own for the app,
//! made with the first still on the device of the time (and again on a
//! new one), its skins loaded in tasks as Options' preview loads them,
//! each still given to the painter as the image of its tile's source.
//! Outlives the pages: kept for the session, so a chooser opened again
//! shows its tiles at once.

use std::cell::RefCell;

use ddi_render::Renderer;
use ddi_render::noteskin::NoteskinPlay;
use ddi_shell::stills::Stills;
use ddi_ui::screens::chooser::Stills as Wanted;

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
            *slot = Some((gfx.generation, Stills::default()));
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

/// A chooser's stills (none: given up): those drawn before shown at once.
pub(crate) fn want(gfx: &Gfx, wanted: &Wanted) {
    let ready = with(gfx, |s| s.want(wanted));
    register(gfx, ready);
}

/// The next still's skin readied and, once in, the still drawn into
/// `encoder`; whether stills still wait (frames go on meanwhile).
pub(crate) fn step(gfx: &Gfx, encoder: &mut wgpu::CommandEncoder) -> bool {
    let (drawn, pending) = with(gfx, |s| {
        // A chooser gone however it went (its page navigated away, a
        // `surface` closing it): its tiles given up.
        s.tidy();
        if !s.pending() {
            return (Vec::new(), false);
        }
        let drawn = s.step(
            &gfx.device,
            &gfx.queue,
            encoder,
            gfx.float_format(),
            |key, layout, env| Load::start(key, layout, env, || {}),
            |preview, prepared| {
                let images = prepared.images;
                preview.set_noteskin(
                    &gfx.device,
                    &gfx.queue,
                    Some(prepared.play),
                    |renderer: &mut Renderer, play: &mut NoteskinPlay| {
                        crate::game_loop::upload_noteskin(
                            renderer,
                            &gfx.device,
                            &gfx.queue,
                            play,
                            &images,
                        );
                    },
                );
                // On the device once the frame is submitted.
                crate::web::screen::close_after_submit(images.into_iter().flatten());
            },
        );
        (drawn, s.pending())
    });
    register(gfx, drawn);
    pending
}

/// Whether stills wait to be drawn.
pub(crate) fn pending() -> bool {
    SLOT.with(|slot| slot.borrow().as_ref().is_some_and(|(_, s)| s.pending()))
}
