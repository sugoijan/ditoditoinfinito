//! A song's scripted backgrounds and foregrounds readied for its plays
//! (`docs/plans/scripted-backgrounds.md`), off the event loop's way: their
//! files read and their images decoded on a thread, their Lua run on the
//! event loop (a song's VM stays on the thread it was made on) in slices
//! of `ddi_noteskin::lua::LOAD_SLICE` fuel, at most [`LUA_TURN`] a poll,
//! as the web runs them between its frames (`crates/web/src/scripts.rs`),
//! then their sounds decoded and the texts `Init` left drawn on a thread.
//! The host keeps what loaded ([`Ready`]) while no view holds it, so a
//! view made again after a lost device takes it as it was.

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};

use ddi_library::backgrounds;
use ddi_session::backgrounds::MAX_CHANGE_SIDE;
use ddi_session::scripted::{FileKind, Scripts, Sizes, SongFiles};
use ddi_ui::state::settings::Settings;

use super::load::{Files, Loaded};
use super::view::Rgba;
use crate::audio::Sound;

/// The scripts' view.
pub type ScriptView = ddi_shell::scripted::ScriptView<Rgba>;

/// The longest the scripts' Lua runs in one poll (a slice may end past
/// it): the loop draws between polls.
pub const LUA_TURN: Duration = Duration::from_millis(6);

/// A song's scripts loaded: their view (the runtime, the images it
/// loads, the texts drawn so far), their sounds decoded at the music's
/// rate, by file relative to the song's folder, and their movies' files
/// (`docs/plans/phase-8-gaps.md`, step 3).
pub struct Ready {
    pub view: ScriptView,
    pub sounds: HashMap<String, Sound>,
    pub movies: Vec<(String, Result<super::load::MovieAt, String>)>,
}

/// What the reading thread hands over: the texts, the images' sizes and
/// the images.
struct Read {
    files: SongFiles,
    sizes: Sizes,
    images: Vec<(String, Rgba)>,
}

/// What the finishing thread hands over: the sounds, the texts drawn and
/// the movies' files.
struct Finished {
    sounds: HashMap<String, Sound>,
    texts: Vec<(String, Rgba, [f32; 2])>,
    movies: Vec<(String, Result<super::load::MovieAt, String>)>,
}

/// The scripts' Lua load, run in slices.
type LuaLoad = Pin<Box<dyn Future<Output = Result<Option<Scripts>, String>>>>;

enum Step {
    /// Their files read on a thread.
    Reading(Receiver<Read>),
    /// Their Lua run on this thread, a slice at a time.
    Lua {
        load: LuaLoad,
        images: Vec<(String, Rgba)>,
        screen: [f64; 2],
    },
    /// Their sounds decoded and texts drawn on a thread.
    Finishing(Box<ScriptView>, Receiver<Finished>),
    Done,
}

/// A song's scripts being readied.
pub struct ScriptLoad {
    step: Step,
    /// What the finishing thread needs.
    files: Files,
    rate: u32,
    wake: Option<Arc<dyn Fn() + Send + Sync>>,
    /// The song's layers' schedules and its foregrounds, as stored (the
    /// play retimes the foregrounds by its song offset).
    layers: [Vec<backgrounds::BgSegment>; backgrounds::LAYERS],
    foregrounds: Vec<backgrounds::Foreground>,
    env: Option<ddi_noteskin::lua::Env>,
    /// The slices of the Lua the last poll ran ([`ScriptLoad::slices`]).
    slices: u32,
}

impl ScriptLoad {
    /// Starts readying `loaded`'s scripts for plays with `settings` (told
    /// StepMania's 4:3 screen under a 4:3 frame, its 16:9 one otherwise);
    /// `None` when there are none to show. `wake` wakes the loop when a
    /// thread is done.
    pub fn start(
        loaded: &Loaded,
        settings: &Settings,
        wake: Option<Arc<dyn Fn() + Send + Sync>>,
    ) -> Option<ScriptLoad> {
        let e = &loaded.entry;
        if settings.bg_brightness <= 0.0 || e.bg_scripts.is_empty() {
            return None;
        }
        let dir = loaded.files.dir();
        let (pack, song) = (dir.parent().file_name(), dir.file_name());
        let songs = SongFiles::new(pack.to_string(), song.to_string(), &e.bg_scripts);
        let (tx, rx) = mpsc::channel();
        let files = loaded.files.clone();
        let w = wake.clone();
        let _ = std::thread::Builder::new()
            .name("ddi-scripts".into())
            .spawn(move || {
                if tx.send(read(&files, songs)).is_ok()
                    && let Some(w) = w
                {
                    w();
                }
            });
        let folders = backgrounds::script_folders_of(&e.bg_scripts);
        let aspect = ddi_session::scripted::frame_aspect(settings.background_frame);
        Some(ScriptLoad {
            step: Step::Reading(rx),
            files: loaded.files.clone(),
            rate: loaded.music.rate,
            wake,
            layers: super::view::schedule(&loaded.song, loaded),
            foregrounds: backgrounds::foregrounds(&loaded.song, &folders),
            env: Some(ddi_session::scripted::env(&loaded.song, aspect)),
            slices: 0,
        })
    }

    /// Whether the Lua runs: nothing wakes the loop, the host polls again
    /// shortly.
    pub fn running(&self) -> bool {
        matches!(self.step, Step::Lua { .. })
    }

    /// How many slices of the Lua the last poll ran: what runs between
    /// two of the host's turns, at most `ddi_noteskin::lua::LOAD_SLICE`
    /// fuel of each of the scripts' functions. A poll runs slices until
    /// `turn` has passed, so the last one it runs is the first past it.
    pub fn slices(&self) -> u32 {
        self.slices
    }

    /// Moves the load on, running the Lua for at most about `turn`: once
    /// it is over, the scripts (`None`: none to show, or they did not
    /// load, noted on the log; the song background shows in their place).
    pub fn poll(&mut self, turn: Duration) -> Option<Option<Ready>> {
        self.slices = 0;
        loop {
            match std::mem::replace(&mut self.step, Step::Done) {
                Step::Reading(rx) => match rx.try_recv() {
                    Ok(read) => self.step = self.lua(read),
                    Err(TryRecvError::Empty) => {
                        self.step = Step::Reading(rx);
                        return None;
                    }
                    Err(TryRecvError::Disconnected) => return Some(None),
                },
                Step::Lua {
                    mut load,
                    images,
                    screen,
                } => {
                    let started = Instant::now();
                    let mut cx = Context::from_waker(Waker::noop());
                    let loaded = loop {
                        self.slices += 1;
                        match load.as_mut().poll(&mut cx) {
                            Poll::Ready(r) => break r,
                            Poll::Pending if started.elapsed() >= turn => {
                                self.step = Step::Lua {
                                    load,
                                    images,
                                    screen,
                                };
                                return None;
                            }
                            Poll::Pending => {}
                        }
                    };
                    match loaded {
                        Ok(Some(scripts)) => {
                            for note in scripts.notes() {
                                ddi_log::info!(
            target: "ddi::scripts",
            note = %ddi_noteskin::said::song_text(&note.to_string()),
            "a note on their load"
        );
                            }
                            let sounds = scripts.sound_files();
                            let movies: Vec<String> =
                                scripts.movies().into_iter().map(|m| m.path).collect();
                            let mut view = ScriptView::default();
                            view.set(Some(scripts), screen, images);
                            // Their text as Init left it, drawn now rather
                            // than in a frame (the system's fonts are read
                            // the first time).
                            let texts = view.measure();
                            self.step =
                                Step::Finishing(Box::new(view), self.finish(sounds, texts, movies));
                        }
                        Ok(None) => return Some(None),
                        Err(why) => {
                            ddi_log::warn!(
                                target: "ddi::scripts",
                                why = %ddi_noteskin::said::song_text(&why.to_string()),
                                "the song's scripts did not load"
                            );
                            return Some(None);
                        }
                    }
                }
                Step::Finishing(mut view, rx) => {
                    let finished = match rx.try_recv() {
                        Ok(f) => f,
                        Err(TryRecvError::Empty) => {
                            self.step = Step::Finishing(view, rx);
                            return None;
                        }
                        // Shown without them.
                        Err(TryRecvError::Disconnected) => Finished {
                            sounds: HashMap::new(),
                            texts: Vec::new(),
                            movies: Vec::new(),
                        },
                    };
                    for (text, image, size) in finished.texts {
                        view.add_text(text, image, size);
                    }
                    return Some(Some(Ready {
                        view: *view,
                        sounds: finished.sounds,
                        movies: finished.movies,
                    }));
                }
                Step::Done => return Some(None),
            }
        }
    }

    /// Readies the scripts to their end on this thread (tests).
    pub fn wait(mut self) -> Option<Ready> {
        loop {
            if let Some(r) = self.poll(Duration::from_secs(60)) {
                return r;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// The Lua's load over what was read, a slice each turn.
    fn lua(&mut self, read: Read) -> Step {
        let Read {
            files,
            sizes,
            images,
        } = read;
        let env = self.env.take().unwrap_or_default();
        let screen = env.screen;
        let layers = std::mem::take(&mut self.layers);
        let foregrounds = std::mem::take(&mut self.foregrounds);
        let clock = super::skins::clock();
        let load = Box::pin(async move {
            // A turn of the host: the poll ends there.
            let mut pause = || -> Pin<Box<dyn Future<Output = ()>>> {
                let mut paused = false;
                Box::pin(std::future::poll_fn(move |_| {
                    if std::mem::replace(&mut paused, true) {
                        Poll::Ready(())
                    } else {
                        Poll::Pending
                    }
                }))
            };
            Scripts::load_sliced(
                files,
                env,
                &layers,
                &foregrounds,
                &sizes,
                clock,
                Some(&mut pause),
            )
            .await
        });
        Step::Lua {
            load,
            images,
            screen,
        }
    }

    /// Decodes `sounds` and draws `texts` on a thread.
    fn finish(
        &self,
        sounds: Vec<String>,
        texts: Vec<String>,
        movies: Vec<String>,
    ) -> Receiver<Finished> {
        let (tx, rx) = mpsc::channel();
        let (files, rate, wake) = (self.files.clone(), self.rate, self.wake.clone());
        let _ = std::thread::Builder::new()
            .name("ddi-scripts".into())
            .spawn(move || {
                let mut out = Finished {
                    sounds: HashMap::new(),
                    texts: Vec::new(),
                    // Where each is (a zip's compressed one extracted once).
                    movies: movies
                        .into_iter()
                        .map(|m| {
                            let at = files.movie(&m);
                            (m, at)
                        })
                        .collect(),
                };
                // At the music's rate.
                for f in sounds {
                    let ext = f.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
                    // Its kind alone in the log: the file is the song's,
                    // and what was said of it names it.
                    let sound = files.read(&f).map_err(|_| "not read").and_then(|bytes| {
                        crate::audio::decoder::sound(
                            bytes,
                            ext.as_deref(),
                            Default::default(),
                            rate,
                        )
                        .map_err(|_| "not decoded")
                    });
                    match sound {
                        Ok(sound) => {
                            out.sounds.insert(f, sound);
                        }
                        Err(kind) => {
                            ddi_log::warn!(target: "ddi::scripts", kind, "a sound was not read")
                        }
                    }
                }
                for text in texts {
                    if let Some((image, size)) = text_image(&text) {
                        out.texts.push((text, image, size));
                    }
                }
                if tx.send(out).is_ok()
                    && let Some(w) = wake
                {
                    w();
                }
            });
        rx
    }
}

/// A text of the scripts drawn white, as a work's layers' text is drawn,
/// and its size.
pub fn text_image(text: &str) -> Option<(Rgba, [f32; 2])> {
    let size = ddi_session::scripted::TEXT_SIZE;
    super::stage::text_image(text, size, "#ffffff").map(|(image, (w, h))| (image, [w, h]))
}

/// The scripts' files read where the library found them: the Lua and
/// the other actor files as text, the images decoded (and their own
/// sizes).
fn read(files: &Files, mut songs: SongFiles) -> Read {
    let mut sizes = Sizes::default();
    let mut images = Vec::new();
    for f in songs.files.clone() {
        match FileKind::of(&f) {
            FileKind::Text => {
                if let Ok(bytes) = files.read(&f) {
                    let text = String::from_utf8_lossy(&bytes).into_owned();
                    songs.texts.push((f, text));
                }
            }
            FileKind::Image => {
                let source = files.source(&f);
                if let Some((size, data, own)) = crate::images::load_sized(&source, MAX_CHANGE_SIDE)
                {
                    sizes.insert(&f, own);
                    images.push((f, Rgba { size, data }));
                }
            }
            // Its size, for its sprites (`ddi_library::video::dimensions`).
            FileKind::Movie => {
                if let Some(size) = files
                    .read_head(&f, ddi_library::video::SNIFF_LEN)
                    .ok()
                    .and_then(|head| ddi_library::video::dimensions(&head))
                {
                    sizes.insert(&f, size);
                }
            }
            FileKind::Other => {}
        }
    }
    Read {
        files: songs,
        sizes,
        images,
    }
}
