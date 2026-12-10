//! The Generated background's choosers' music on desktop (round CH5,
//! `ddi_shell::stills::ChooserMusic`): an excerpt of a bundled song's
//! preview decoded and analyzed on a thread of its own, once a session,
//! the first time a chooser's generated tile wants it; kept for the run.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, TryRecvError};

use ddi_shell::stills::{ChooserMusic, EXCERPT_SECONDS, MusicExcerpt};

/// What is made once a run on a thread of its own (the music, the
/// picture): not asked yet, being made, or made (`None`: none could be),
/// kept as `T` from the thread's `M`.
enum MadeOnce<M, T> {
    Idle,
    Making(Receiver<Option<M>>),
    Made(Option<T>),
}

impl<M: Send + 'static, T: Clone> MadeOnce<M, T> {
    /// What `make` gives, its making begun on a thread named `name` at the
    /// first call (`what` the lines on stderr say), kept as `keep` makes
    /// it: `Some` once made (`Some(None)`: none could be), `None`
    /// meanwhile.
    fn poll(
        &mut self,
        (name, what): (&str, &'static str),
        make: fn() -> Result<M, String>,
        keep: impl FnOnce(M) -> T,
    ) -> Option<Option<T>> {
        if matches!(self, MadeOnce::Idle) {
            let made = crate::os::thread(name, move || {
                let made = make();
                if let Err(e) = &made {
                    ddi_shell::records::chooser_music_unmade(what, &ddi_session::said::other(e));
                }
                made.ok()
            });
            *self = match made {
                Ok(rx) => MadeOnce::Making(rx),
                Err(e) => {
                    ddi_log::warn!(target: "ddi::chooser_music", what, error = %ddi_session::said::io(&e), "no thread");
                    MadeOnce::Made(None)
                }
            };
        }
        if let MadeOnce::Making(rx) = self {
            match rx.try_recv() {
                Ok(m) => *self = MadeOnce::Made(m.map(keep)),
                Err(TryRecvError::Disconnected) => *self = MadeOnce::Made(None),
                Err(TryRecvError::Empty) => {}
            }
        }
        match self {
            MadeOnce::Made(m) => Some(m.clone()),
            _ => None,
        }
    }
}

thread_local! {
    static STATE: RefCell<MadeOnce<ChooserMusic, Rc<ChooserMusic>>> = const { RefCell::new(MadeOnce::Idle) };
}

/// The music once made (`Some(None)`: none could be), its making begun
/// on a thread at the first call; `None` meanwhile.
pub fn music() -> Option<Option<Rc<ChooserMusic>>> {
    STATE.with_borrow_mut(|s| s.poll(("ddi-chooser-music", "chooser music"), make, Rc::new))
}

/// The first bundled song's preview, decoded from its start for
/// [`EXCERPT_SECONDS`] and analyzed.
fn make() -> Result<ChooserMusic, String> {
    let started = std::time::Instant::now();
    let id = ddi_ui::screens::sample::bundled()
        .into_iter()
        .map(|s| s.id)
        .next()
        .ok_or("no bundled song")?;
    let dir = crate::images::assets().join("songs").join(&id);
    let chart = std::fs::read_dir(&dir)
        .map_err(|e| e.to_string())?
        .flatten()
        .map(|e| e.path())
        .find(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("ssc") || e.eq_ignore_ascii_case("sm"))
        })
        .ok_or("no simfile")?;
    let ext = chart
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("sm")
        .to_ascii_lowercase();
    let text = std::fs::read_to_string(&chart).map_err(|e| e.to_string())?;
    let song = ddi_chart::formats::sm::parse_simfile(&text, &ext).map_err(|e| e.to_string())?;
    let music = dir.join(song.music.as_deref().ok_or("no music")?);
    let bytes = std::fs::read(&music).map_err(|e| e.to_string())?;
    let from = song.preview_start.max(0.0);
    let audio = ddi_platform::decode_all::decode_range(
        &bytes,
        music.extension().and_then(|e| e.to_str()),
        ddi_platform::decode_all::Range {
            from,
            // The song second it ends at (as a preview's).
            until: Some(from + EXCERPT_SECONDS),
            target: Default::default(),
        },
    )
    .map_err(|e| e.to_string())?;
    let bpm = song.timing.bpm_at_beat(song.timing.beat_at(from)).abs();
    let bpm = if bpm.is_finite() && bpm > 0.0 { bpm } else { 120.0 };
    let frames = audio.channels.first().map_or(0, Vec::len);
    let mut excerpt = MusicExcerpt::new(f64::from(audio.sample_rate), frames, from, bpm);
    let channels: Vec<&[f32]> = audio.channels.iter().map(Vec::as_slice).collect();
    excerpt.add_planar(&channels);
    excerpt.step(usize::MAX);
    let made = excerpt.finish();
    ddi_log::debug!(
        target: "ddi::chooser_music",
        song = %ddi_session::said::song(&id),
        from_s = from,
        frames = made.series.frames(),
        took_ms = started.elapsed().as_secs_f64() * 1000.0,
        "made"
    );
    Ok(made)
}

/// The scenes' song picture (round PX-C, `ddi_shell::stills::ScenePicture`):
/// the same bundled song's background picture, read and made smaller on a
/// thread of its own, once a run, the first time a scene's backdrop wants
/// it; kept for the run.
type Picture = ([u32; 2], Vec<u8>);

thread_local! {
    static PICTURE: RefCell<MadeOnce<Picture, std::sync::Arc<Picture>>> =
        const { RefCell::new(MadeOnce::Idle) };
}

/// The picture's longest side, pixels: as large as a tile shows it.
const PICTURE_SIDE: u32 = 640;

/// The picture once made (`Some(None)`: none could be), its making begun
/// on a thread at the first call; `None` meanwhile.
pub fn picture() -> Option<Option<ddi_shell::stills::ScenePicture>> {
    let made = PICTURE
        .with_borrow_mut(|s| s.poll(("ddi-chooser-picture", "chooser picture"), make_picture, std::sync::Arc::new))?;
    Some(made.map(|image| ddi_shell::stills::ScenePicture {
        size: image.0,
        write: Box::new(move |queue, texture| {
            ddi_render::write_rgba(queue, texture, image.0, &image.1);
        }),
    }))
}

/// The first bundled song's background picture, its longest side at most
/// [`PICTURE_SIDE`].
fn make_picture() -> Result<Picture, String> {
    let background = ddi_ui::screens::sample::bundled()
        .into_iter()
        .next()
        .and_then(|s| s.background)
        .ok_or("no bundled background")?;
    let bytes = std::fs::read(crate::images::assets().join(&background)).map_err(|e| e.to_string())?;
    let image = image::load_from_memory(&bytes).map_err(|e| e.to_string())?;
    let image = image.thumbnail(PICTURE_SIDE, PICTURE_SIDE).to_rgba8();
    Ok(([image.width(), image.height()], image.into_raw()))
}
