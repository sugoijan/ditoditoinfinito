//! The Generated background's choosers' music on the web (round CH5,
//! `ddi_shell::stills::ChooserMusic`): an excerpt of the first bundled
//! song's preview, read and decoded on an `OfflineAudioContext` (no audio
//! starts, no gesture needed), analyzed a few milliseconds each animation
//! frame; once a session, the first time a chooser's generated tile wants
//! it, kept for the session (a new device's stills take it at once).

use std::cell::RefCell;
use std::rc::Rc;

use ddi_shell::stills::{ChooserMusic, EXCERPT_SECONDS, MusicExcerpt, excerpt_of};

/// What is made once a session by a task of its own (the music, the
/// picture): not asked yet, being made, or made (`None`: none could be).
enum MadeOnce<T> {
    Idle,
    Making,
    Made(Option<T>),
}

/// What `make` gives, kept in `state`: its making begun at the first call
/// (`what` its warning record says), `Some` once made (`Some(None)`:
/// none could be), `None` meanwhile.
fn made_once<T: Clone + 'static, F: Future<Output = Result<T, String>> + 'static>(
    state: &'static std::thread::LocalKey<RefCell<MadeOnce<T>>>,
    what: &'static str,
    make: fn() -> F,
) -> Option<Option<T>> {
    state.with(|s| {
        let mut s = s.borrow_mut();
        if matches!(*s, MadeOnce::Idle) {
            *s = MadeOnce::Making;
            wasm_bindgen_futures::spawn_local(async move {
                let made = make().await;
                if let Err(e) = &made {
                    ddi_log::warn!(
                        target: "ddi::chooser_music",
                        what,
                        error = %ddi_session::said::js_error(e),
                        "not made"
                    );
                }
                state.with(|s| *s.borrow_mut() = MadeOnce::Made(made.ok()));
            });
        }
        match &*s {
            MadeOnce::Made(m) => Some(m.clone()),
            _ => None,
        }
    })
}

thread_local! {
    static STATE: RefCell<MadeOnce<Rc<ChooserMusic>>> = const { RefCell::new(MadeOnce::Idle) };
}

/// Milliseconds a frame the analysis takes at most.
const BUDGET_MS: f64 = 3.0;

/// The music once made (`Some(None)`: none could be), its making begun at
/// the first call; `None` meanwhile.
pub(crate) fn music() -> Option<Option<Rc<ChooserMusic>>> {
    made_once(&STATE, "chooser music", || async { make().await.map(Rc::new) })
}

fn now_ms() -> f64 {
    web_sys::window()
        .and_then(|w| w.performance())
        .map_or(0.0, |p| p.now())
}

async fn make() -> Result<ChooserMusic, String> {
    let started = now_ms();
    let manifest = crate::songs::load_manifest().await?;
    let entry = manifest.songs.first().ok_or("no bundled song")?.clone();
    let (mut from, _, bpm) = excerpt_of(&entry);
    // A song's own preview sound starts at its own zero.
    if entry.preview.is_some() {
        from = 0.0;
    }
    let bytes = crate::songs::load_preview_music(&entry).await?;
    let decoder = crate::web::audio::AudioDecoder::offline(48_000.0).ok_or("no offline context")?;
    let buffer = decoder.decode(&bytes, Default::default()).await?;
    let rate = f64::from(buffer.sample_rate());
    let start = ((from * rate) as usize).min(buffer.length() as usize);
    let frames = ((EXCERPT_SECONDS * rate) as usize).min(buffer.length() as usize - start);
    let channels = (buffer.number_of_channels() as usize).max(1);
    let mut planar = vec![vec![0.0f32; frames]; channels];
    for (c, data) in planar.iter_mut().enumerate() {
        let _ = buffer.copy_from_channel_with_start_in_channel(data, c as i32, start as u32);
    }
    let mut excerpt = MusicExcerpt::new(rate, frames, from, bpm);
    let refs: Vec<&[f32]> = planar.iter().map(Vec::as_slice).collect();
    excerpt.add_planar(&refs);
    drop(planar);
    loop {
        let until = now_ms() + BUDGET_MS;
        let mut done = false;
        while !done && now_ms() < until {
            done = excerpt.step(16);
        }
        if done {
            break;
        }
        crate::editor::next_frame().await;
    }
    let made = excerpt.finish();
    ddi_log::debug!(
        target: "ddi::chooser_music",
        song = %entry.id,
        from_s = from,
        frames = made.series.frames(),
        took_ms = (now_ms() - started).round(),
        "the choosers' music analyzed"
    );
    Ok(made)
}

thread_local! {
    /// The scenes' song picture (round PX-C, `ddi_shell::stills::ScenePicture`):
    /// the same bundled song's background picture, decoded by the browser
    /// (made smaller), once a session, the first time a scene's backdrop
    /// wants it; kept for the session.
    static PICTURE: RefCell<MadeOnce<Rc<web_sys::ImageBitmap>>> = const { RefCell::new(MadeOnce::Idle) };
}

/// The picture's longest side, pixels: as large as a tile shows it.
const PICTURE_SIDE: u32 = 640;

/// The picture once made (`Some(None)`: none could be), its making begun
/// at the first call; `None` meanwhile.
pub(crate) fn picture() -> Option<Option<ddi_shell::stills::ScenePicture>> {
    let made = made_once(&PICTURE, "chooser picture", || async { make_picture().await.map(Rc::new) })?;
    Some(made.map(|bitmap| ddi_shell::stills::ScenePicture {
        size: [bitmap.width(), bitmap.height()],
        write: Box::new(move |queue, texture| {
            crate::web::gfx::copy_bitmap(queue, &bitmap, texture, bitmap.width(), bitmap.height());
        }),
    }))
}

/// The first bundled song's background picture, decoded.
async fn make_picture() -> Result<web_sys::ImageBitmap, String> {
    let manifest = crate::songs::load_manifest().await?;
    let entry = manifest.songs.first().ok_or("no bundled song")?.clone();
    let blob = crate::songs::load_background(&entry, &ddi_library::backgrounds::BgImage::Song, &[], None)
        .await?
        .ok_or("no background")?;
    crate::web::image::decode(&blob, PICTURE_SIDE).await
}
