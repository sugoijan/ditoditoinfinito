//! The announcer's voice for a play on desktop (plan `announcers`,
//! step 4): the chosen announcer found in the song folders
//! (`crate::library::announcers`), the sounds a play of the chart
//! decodes (`ddi_session::announcer::wanted`, the turns kept for the run)
//! read and decoded on a thread, and handed to the play as they come
//! ([`VoiceLoad::poll`]). Start never waits for them. Song select's lines
//! load the same way (`For::Menu`, step 5).

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, LazyLock, Mutex};

use ddi_library::announcer::Line;
use ddi_session::announcer::kept::{self, Takes};
use ddi_session::announcer::{Bags, For, Made, SharedVoice, TakeId};

use crate::audio::Sound;
use crate::library::announcers::DiskAnnouncer;

/// The lines' turns, for the run of the game (each take heard moves
/// them on, [`ddi_session::announcer::Voice::on_heard`]).
static BAGS: LazyLock<Mutex<Bags>> = LazyLock::new(|| {
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |d| d.as_nanos() as u64);
    Mutex::new(Bags::new(seed))
});

thread_local! {
    /// TESTING ONLY: this thread's own turns ([`seed_for_tests`]).
    static TEST_BAGS: std::cell::RefCell<Option<Arc<Mutex<Bags>>>> =
        const { std::cell::RefCell::new(None) };
}

/// TESTING ONLY: the voices this thread loads from now on take their
/// sounds from turns of their own, begun anew from `seed`, rather
/// than from the run's (seeded by the time, and shared by every thread):
/// so which take of each line a test's play says, and how long it
/// speaks, is the same in every run and whatever other tests load.
pub fn seed_for_tests(seed: u64) {
    TEST_BAGS.with_borrow_mut(|b| *b = Some(Arc::new(Mutex::new(Bags::new(seed)))));
}

/// What the thread sends.
enum Arrived {
    /// How the voice was made ([`Takes`]).
    Made(Made),
    /// The run's turns' key for its takes (`Kept::bag_key`): each take
    /// heard moves them on.
    Turns(String),
    /// The lines being decoded, each with how many of its sounds.
    Expect(Vec<(Line, usize)>),
    /// What its script says of its lines and takes beyond their sounds
    /// (round S7a: classes, senses, conditions).
    Marks(Box<ddi_library::announcer::pool::Marks>),
    /// A sound of a line, from its file (its path in the announcer), and
    /// its tail (`ddi_library::announcer::tail`, measured on the thread);
    /// its take where a play's log names it ([`Takes::named`]).
    Sound(Line, String, Sound, f64, Option<TakeId>),
    /// A sound, or every one, not read: in a word or two (`not found`,
    /// `not opened`, `not read`, `not decoded`), for the log, never what
    /// was said of it (a file's path may be in it).
    Failed(&'static str),
    /// Its script was stopped by the clock alone (round SF): not held
    /// against it; a voice kept for later is made again.
    Again,
}

/// A kept play's replay's voice, asked for ([`VoiceLoad::start`]).
pub struct ReplayAsk {
    /// Its announcer log, where it tells the replay
    /// (`ddi_ui::state::history::Replay::announcer_log`).
    pub log: Option<ddi_session::announcer::AnnouncerLog>,
    /// The announcer its record's settings name (a play kept before the
    /// log, or without one).
    pub own: Option<String>,
}

impl ReplayAsk {
    /// The announcer, its takes and its play's choices (its own
    /// announcer's), the player's announcer `current`, `installed` saying
    /// which are.
    fn decide(
        self,
        current: String,
        installed: impl Fn(&str) -> bool,
    ) -> (String, Takes, Option<String>) {
        let Some(voice) = kept::replay_voice(
            self.log.as_ref(),
            self.own.as_deref(),
            Some(&current),
            installed,
        ) else {
            return (current, Takes::Play, None);
        };
        let takes = Takes::of_replay(&voice, self.log.as_ref());
        match voice {
            kept::ReplayVoice::Stored { key, .. } => {
                (key, takes, self.log.map(|l| l.announcer.choice))
            }
            kept::ReplayVoice::Seeded { key, .. } | kept::ReplayVoice::Fresh { key } => {
                (key, takes, None)
            }
        }
    }
}

/// The tail of an announcer's `sound` as decoded: the seconds after its
/// voice ends (`voice-tail-v0`, `ddi_library::announcer::tail`), which
/// the voice does not count as the line being said.
pub fn tail(sound: &Sound) -> f64 {
    ddi_library::announcer::tail::tail_interleaved(
        &sound.data,
        usize::from(sound.channels),
        sound.rate,
    )
}

/// An announcer's sounds being decoded for a play.
pub struct VoiceLoad {
    pub voice: SharedVoice<Sound>,
    rx: Receiver<Arrived>,
    /// The thread ended and all it sent was taken in.
    done: bool,
    /// [`Arrived::Again`] came: [`VoiceLoad::again`].
    again: bool,
    /// The sounds taken in.
    sounds: usize,
    /// The thread's own turns, a test's ([`seed_for_tests`]).
    test_bags: Option<Arc<Mutex<Bags>>>,
}

/// Tests: the decode thread waits this long before it begins, as a
/// loaded machine would have it ([`set_test_delay`]).
static TEST_DELAY_MS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Tests: every voice's decode thread started from now on begins `ms`
/// later (0: at once), so a test that waits for the voice by counting
/// instead of asking ([`VoiceLoad::done`]) fails rather than passing by
/// luck.
pub fn set_test_delay(ms: u64) {
    TEST_DELAY_MS.store(ms, std::sync::atomic::Ordering::Relaxed);
}

/// Tests: while set, every voice's decode thread waits before it begins
/// ([`hold_test_voices`]).
static TEST_HOLD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Tests: from `on`, every voice's decode thread waits to begin until it
/// is called with `false`, so that a test has a voice's sounds come at a
/// moment of its choosing (after a play's end, review 5).
pub fn hold_test_voices(on: bool) {
    TEST_HOLD.store(on, std::sync::atomic::Ordering::Relaxed);
}

impl VoiceLoad {
    /// Announcer `key`'s sounds `of` a play or song select, drawn as
    /// `takes` says, decoded at `rate` Hz; `wake` is called as each comes.
    /// A kept play's `replay`: its own announcer where it is installed,
    /// else `key` (the player's), its takes as its log has them
    /// ([`kept::replay_voice`], decided on the thread, where the
    /// announcers are looked for).
    pub fn start(
        key: String,
        folders: Vec<PathBuf>,
        of: For,
        takes: Takes,
        replay: Option<ReplayAsk>,
        rate: u32,
        wake: Option<Arc<dyn Fn() + Send + Sync>>,
    ) -> VoiceLoad {
        let (tx, rx) = mpsc::channel();
        let test_bags = TEST_BAGS.with_borrow(Clone::clone);
        let own_bags = test_bags.clone();
        // The player's choices for each announcer (its language), read
        // here: the game's language is this thread's.
        let params = ddi_ui::state::settings::Settings::cached()
            .announcer_params
            .clone();
        let game = ddi_l10n::current().tag.to_string();
        let _ = std::thread::Builder::new()
            .name("ddi-announcer".into())
            .spawn(move || {
                let delay = TEST_DELAY_MS.load(std::sync::atomic::Ordering::Relaxed);
                if delay > 0 {
                    std::thread::sleep(std::time::Duration::from_millis(delay));
                }
                while TEST_HOLD.load(std::sync::atomic::Ordering::Relaxed) {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                // Ours without walking the song folders; the folders'
                // as found since the library last scanned.
                let find = |key: &str| -> Option<DiskAnnouncer> {
                    let found: Arc<[DiskAnnouncer]> = if ddi_library::announcer::is_bundled(key) {
                        crate::library::announcers::bundled().into()
                    } else {
                        crate::library::announcers::found(&folders)
                    };
                    found.iter().find(|a| a.key() == key).cloned()
                };
                let (key, takes, choice) = match replay {
                    Some(r) => r.decide(key, |k| find(k).is_some()),
                    None => (key, takes, None),
                };
                let Some(a) = find(&key) else {
                    let _ = tx.send(Arrived::Failed("not found"));
                    return;
                };
                let values = params.get(&key).cloned().unwrap_or_default();
                let values = match &choice {
                    Some(c) => kept::values_for(c, &values),
                    None => values,
                };
                let bags: &Mutex<Bags> = test_bags.as_deref().unwrap_or(&BAGS);
                // A thread of its own: the script's fuel decides, the
                // clock a far backstop (round SF, `script::Hold::Own`).
                let (kept, stop) = a.kept.resolve_holding(
                    &values,
                    &game,
                    ddi_library::announcer::script::Hold::Own,
                );
                if let Some(stop) = stop {
                    ddi_session::announcer::script_stopped(&key, &stop);
                    if !stop.stands() {
                        let _ = tx.send(Arrived::Again);
                    }
                }
                let reader = match a.reader() {
                    Ok(r) => r,
                    Err(_) => {
                        let _ = tx.send(Arrived::Failed("not opened"));
                        return;
                    }
                };
                let read =
                    |file: &ddi_library::path::RelPath| reader.read(&a.name_in_reader(file)).ok();
                // A replay's own announcer: its stored takes, where each
                // reads as it was (plan `announcer-revamp`, section 2.22).
                let mut stored_bytes = std::collections::BTreeMap::new();
                let stored = match &takes {
                    Takes::Replay {
                        stored: Some(stored),
                        seed,
                    } => {
                        let found = kept::takes_as_they_were(stored, |path| {
                            let bytes = read(ddi_library::path::RelPath::new(path))?;
                            stored_bytes.insert(path.to_string(), bytes.clone());
                            Some(bytes)
                        });
                        found.then(|| kept::stored_wanted(stored, &kept, of, *seed))
                    }
                    _ => None,
                };
                let (made, wanted) = match stored {
                    Some(wanted) => (Some(Made::Stored), wanted),
                    None => {
                        stored_bytes.clear();
                        match bags.lock() {
                            Ok(mut bags) => kept::draw(&takes, &key, &kept, of, &mut bags),
                            Err(_) => return,
                        }
                    }
                };
                if let Some(made) = made {
                    let _ = tx.send(Arrived::Made(made));
                }
                let _ = tx.send(Arrived::Turns(kept.bag_key()));
                if !kept.marks.is_empty() {
                    let _ = tx.send(Arrived::Marks(Box::new(kept.marks.clone())));
                }
                let _ = tx.send(Arrived::Expect(
                    wanted.iter().map(|(l, f)| (*l, f.len())).collect(),
                ));
                for (line, files) in wanted {
                    for file in files {
                        let bytes = stored_bytes.remove(file.as_str()).or_else(|| read(&file));
                        let take = bytes
                            .as_ref()
                            .filter(|_| takes.named())
                            .map(|b| TakeId::of(file.as_str(), b));
                        let sound = bytes.ok_or("not read").and_then(|bytes| {
                            crate::audio::decoder::sound(
                                bytes,
                                file.extension(),
                                Default::default(),
                                rate,
                            )
                            .map_err(|_| "not decoded")
                        });
                        let sent = tx.send(match sound {
                            Ok(s) => {
                                let tail = tail(&s);
                                Arrived::Sound(line, file.to_string(), s, tail, take)
                            }
                            Err(kind) => Arrived::Failed(kind),
                        });
                        // The play went: no more.
                        if sent.is_err() {
                            return;
                        }
                        if let Some(w) = &wake {
                            w();
                        }
                    }
                }
            });
        VoiceLoad {
            voice: Default::default(),
            rx,
            done: false,
            again: false,
            sounds: 0,
            test_bags: own_bags,
        }
    }

    /// Takes in what was decoded since.
    pub fn poll(&mut self) {
        loop {
            match self.rx.try_recv() {
                Ok(Arrived::Made(made)) => self.voice.borrow_mut().set_made(made),
                Ok(Arrived::Turns(key)) => {
                    let own = self.test_bags.clone();
                    self.voice.borrow_mut().on_heard(move |line, file| {
                        let bags: &Mutex<Bags> = own.as_deref().unwrap_or(&BAGS);
                        if let Ok(mut b) = bags.lock() {
                            b.heard(&key, line, file);
                        }
                    });
                }
                Ok(Arrived::Expect(lines)) => self.voice.borrow_mut().expect_sounds(lines),
                Ok(Arrived::Marks(marks)) => self.voice.borrow_mut().set_marks(&marks),
                Ok(Arrived::Sound(line, file, sound, tail, take)) => {
                    self.sounds += 1;
                    let mut voice = self.voice.borrow_mut();
                    match take {
                        Some(take) => voice.add_take(line, take, sound, tail),
                        None => voice.add_from(line, &file, sound, tail),
                    }
                }
                Ok(Arrived::Failed(kind)) => {
                    ddi_log::warn!(target: "ddi::announcer", kind, "the announcer's sounds were not read")
                }
                Ok(Arrived::Again) => self.again = true,
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.done = true;
                    break;
                }
            }
        }
    }

    /// Every sound that will come has come (the thread ended) and was
    /// taken in by [`VoiceLoad::poll`].
    pub fn done(&self) -> bool {
        self.done
    }

    /// The sounds taken in so far.
    pub fn sounds(&self) -> usize {
        self.sounds
    }

    /// Its announcer's script was stopped by the clock alone (round SF):
    /// a voice kept for later (song select's) is to be made again.
    pub fn again(&self) -> bool {
        self.again
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    /// Every sound under `dir`, sorted.
    fn sounds(dir: &Path) -> Vec<PathBuf> {
        let mut out = Vec::new();
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                out.extend(sounds(&p));
            } else if p.extension().is_some_and(|x| x == "mp3" || x == "ogg" || x == "wav") {
                out.push(p);
            }
        }
        out.sort();
        out
    }

    /// An announcer in a song folder whose sounds do not decode: one
    /// warning a sound, its kind alone, nothing of the files' places,
    /// the folder's name or what the decoder said (round LP).
    #[test]
    fn a_sound_that_does_not_decode_is_a_warning_without_its_path() {
        let root = crate::library::tests::scratch("lp-voice-marker-c41d");
        for line in [
            "gameplay ready",
            "gameplay here we go normal",
            "gameplay cleared",
        ] {
            let dir = root.join("Announcers/Marker Voice c41d").join(line);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("said.ogg"), b"not a sound at all").unwrap();
        }
        let folders = vec![root.clone()];
        let key = crate::library::announcers::found(&folders)
            .iter()
            .map(|a| a.key())
            .find(|k| k.contains("c41d"))
            .expect("the announcer is found");
        let cap = ddi_log::testing::capture("info");
        let mut load = super::VoiceLoad::start(
            key,
            folders,
            ddi_session::announcer::For::Play {
                notes: 100,
                ddi: true,
            },
            ddi_session::announcer::kept::Takes::Play,
            None,
            48_000,
            None,
        );
        let started = std::time::Instant::now();
        while !load.done() {
            assert!(
                started.elapsed().as_secs() < 30,
                "the sounds were never read"
            );
            load.poll();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let records = cap.records();
        let warned: Vec<_> = records
            .iter()
            .filter(|r| r.message == "the announcer's sounds were not read")
            .collect();
        assert!(!warned.is_empty(), "{records:#?}");
        for r in &warned {
            assert_eq!(r.level, ddi_log::Level::Warn);
            assert_eq!(r.target, "ddi::announcer");
            assert_eq!(
                r.field("kind"),
                Some(&ddi_log::Value::Str("not decoded".into()))
            );
        }
        let place = root.to_string_lossy().to_string();
        for r in &records {
            let line = r.line();
            for bad in [
                place.as_str(),
                "c41d",
                "said.ogg",
                "/var/",
                "/Users/",
                "/home/",
                ":\\",
            ] {
                assert!(!line.contains(bad), "{bad} in {line}");
            }
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The built-in announcer as desktop decodes it for a play: every
    /// sound of its stadium-processed lines has a tail (`voice-tail-v0`),
    /// so the next line may start over it; its opening's (ready, restart,
    /// here we go), which kept their dry length, have none, so a play's
    /// opening is placed exactly as before.
    #[test]
    fn the_built_in_announcer_s_lines_have_tails_but_its_opening() {
        let built_in = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/announcers/Clank");
        for lang in ["en", "ja"] {
            let all = sounds(&built_in.join(lang));
            assert!(all.len() > 200, "{lang}: {}", all.len());
            for path in all {
                let line = path.parent().and_then(|p| p.file_name()).unwrap().to_string_lossy();
                let bytes = std::fs::read(&path).unwrap();
                let sound =
                    crate::audio::decoder::sound(bytes, Some("mp3"), Default::default(), 48_000)
                        .unwrap();
                let tail = super::tail(&sound);
                let opening = matches!(
                    &*line,
                    "gameplay ready" | "gameplay restart" | "gameplay here we go normal"
                );
                if opening {
                    assert_eq!(tail, 0.0, "{}", path.display());
                } else {
                    assert!((0.4..1.0).contains(&tail), "{}: {tail}", path.display());
                }
            }
        }
    }

    /// The tails of the sounds under each of `DDI_VOICE_TAILS`'s folders
    /// (`:`-separated; the built-in announcer's voices where none is
    /// given) as desktop decodes them for a play (48 kHz): by folder, how
    /// many have a tail, its median and longest, those without one, and
    /// how long measuring took (this build's; a play decodes about 47).
    /// `cargo test -p ddi-desktop --lib voice::tests::tails -- --ignored --nocapture`
    #[test]
    #[ignore = "a study over a pack's sounds: DDI_VOICE_TAILS"]
    fn tails() {
        let built_in = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/announcers/Clank");
        let dirs: Vec<PathBuf> = match std::env::var("DDI_VOICE_TAILS") {
            Ok(v) => v.split(':').map(PathBuf::from).collect(),
            Err(_) => vec![built_in.join("en"), built_in.join("ja")],
        };
        for dir in dirs {
            let mut tails = Vec::new();
            let mut none = 0;
            let mut untailed = std::collections::BTreeSet::new();
            let mut took = std::time::Duration::ZERO;
            for path in sounds(&dir) {
                let bytes = std::fs::read(&path).unwrap();
                let ext = path.extension().and_then(|e| e.to_str()).map(str::to_string);
                let sound =
                    crate::audio::decoder::sound(bytes, ext.as_deref(), Default::default(), 48_000)
                        .unwrap();
                let began = std::time::Instant::now();
                let tail = super::tail(&sound);
                took += began.elapsed();
                if tail > 0.0 {
                    tails.push(tail);
                } else {
                    none += 1;
                    let line = path.parent().and_then(|p| p.file_name()).unwrap();
                    untailed.insert(line.to_string_lossy().into_owned());
                }
            }
            tails.sort_by(f64::total_cmp);
            let n = tails.len() + none;
            println!(
                "{}: {} with a tail of {} sounds; median {:.3} s, shortest {:.3}, longest {:.3}; \
                 none in {} ({:?}); measured in {:.2} ms",
                dir.display(),
                tails.len(),
                n,
                tails.get(tails.len() / 2).copied().unwrap_or(0.0),
                tails.first().copied().unwrap_or(0.0),
                tails.last().copied().unwrap_or(0.0),
                none,
                untailed,
                took.as_secs_f64() * 1000.0,
            );
        }
    }
}
