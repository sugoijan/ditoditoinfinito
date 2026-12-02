//! The Generated background's choosers' music on desktop (round CH5,
//! `ddi_shell::stills::ChooserMusic`): an excerpt of a bundled song's
//! preview decoded and analyzed on a thread of its own, once a session,
//! the first time a chooser's generated tile wants it; kept for the run.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, TryRecvError};

use ddi_shell::stills::{ChooserMusic, EXCERPT_SECONDS, MusicExcerpt};

enum State {
    Idle,
    Making(Receiver<Option<ChooserMusic>>),
    Made(Option<Rc<ChooserMusic>>),
}

thread_local! {
    static STATE: RefCell<State> = const { RefCell::new(State::Idle) };
}

/// The music once made (`Some(None)`: none could be), its making begun
/// on a thread at the first call; `None` meanwhile.
pub fn music() -> Option<Option<Rc<ChooserMusic>>> {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        if matches!(*s, State::Idle) {
            let (tx, rx) = std::sync::mpsc::channel();
            let made = std::thread::Builder::new()
                .name("ddi-chooser-music".into())
                .spawn(move || {
                    let made = make();
                    if let Err(e) = &made {
                        eprintln!("chooser music: {e}");
                    }
                    let _ = tx.send(made.ok());
                });
            *s = match made {
                Ok(_) => State::Making(rx),
                Err(e) => {
                    eprintln!("chooser music: no thread: {e}");
                    State::Made(None)
                }
            };
        }
        if let State::Making(rx) = &*s {
            match rx.try_recv() {
                Ok(m) => *s = State::Made(m.map(Rc::new)),
                Err(TryRecvError::Disconnected) => *s = State::Made(None),
                Err(TryRecvError::Empty) => {}
            }
        }
        match &*s {
            State::Made(m) => Some(m.clone()),
            _ => None,
        }
    })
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
    eprintln!(
        "chooser music: {id} from {from:.1} s, {} frames, made in {:.0} ms",
        made.series.frames(),
        started.elapsed().as_secs_f64() * 1000.0
    );
    Ok(made)
}

/// The scenes' song picture (round PX-C, `ddi_shell::stills::ScenePicture`):
/// the same bundled song's background picture, read and made smaller on a
/// thread of its own, once a run, the first time a scene's backdrop wants
/// it; kept for the run.
enum PictureState {
    Idle,
    Making(Receiver<Option<([u32; 2], Vec<u8>)>>),
    Made(Option<std::sync::Arc<([u32; 2], Vec<u8>)>>),
}

thread_local! {
    static PICTURE: RefCell<PictureState> = const { RefCell::new(PictureState::Idle) };
}

/// The picture's longest side, pixels: as large as a tile shows it.
const PICTURE_SIDE: u32 = 640;

/// The picture once made (`Some(None)`: none could be), its making begun
/// on a thread at the first call; `None` meanwhile.
pub fn picture() -> Option<Option<ddi_shell::stills::ScenePicture>> {
    PICTURE.with(|s| {
        let mut s = s.borrow_mut();
        if matches!(*s, PictureState::Idle) {
            let (tx, rx) = std::sync::mpsc::channel();
            let made = std::thread::Builder::new()
                .name("ddi-chooser-picture".into())
                .spawn(move || {
                    let made = make_picture();
                    if let Err(e) = &made {
                        eprintln!("chooser picture: {e}");
                    }
                    let _ = tx.send(made.ok());
                });
            *s = match made {
                Ok(_) => PictureState::Making(rx),
                Err(e) => {
                    eprintln!("chooser picture: no thread: {e}");
                    PictureState::Made(None)
                }
            };
        }
        if let PictureState::Making(rx) = &*s {
            match rx.try_recv() {
                Ok(m) => *s = PictureState::Made(m.map(std::sync::Arc::new)),
                Err(TryRecvError::Disconnected) => *s = PictureState::Made(None),
                Err(TryRecvError::Empty) => {}
            }
        }
        match &*s {
            PictureState::Made(m) => Some(m.clone().map(|image| ddi_shell::stills::ScenePicture {
                size: image.0,
                write: Box::new(move |queue, texture| {
                    ddi_render::write_rgba(queue, texture, image.0, &image.1);
                }),
            })),
            _ => None,
        }
    })
}

/// The first bundled song's background picture, its longest side at most
/// [`PICTURE_SIDE`].
fn make_picture() -> Result<([u32; 2], Vec<u8>), String> {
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
