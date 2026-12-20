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
use ddi_session::announcer::cache::{self, Sounds};
use ddi_session::announcer::kept::{self, Plan, Read, ReplayAsk, Takes};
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

/// The sounds kept decoded from one play to the next, for the run of
/// the game whatever the announcer, its level, the language or the
/// player's choices (round EA, B7; round SC: [`cache`], at most
/// [`cache::BOUND`] bytes).
static SOUNDS: LazyLock<Mutex<Sounds<Sound>>> =
    LazyLock::new(|| Mutex::new(Sounds::new(cache::BOUND)));

thread_local! {
    /// TESTING ONLY: this thread's own turns ([`seed_for_tests`]).
    static TEST_BAGS: std::cell::RefCell<Option<Arc<Mutex<Bags>>>> =
        const { std::cell::RefCell::new(None) };
    /// TESTING ONLY: this thread's own sounds kept ([`sounds_for_tests`]).
    static TEST_SOUNDS: std::cell::RefCell<Option<Arc<Mutex<Sounds<Sound>>>>> =
        const { std::cell::RefCell::new(None) };
}

/// TESTING ONLY: the voices this thread loads from now on keep their
/// sounds decoded in a store of their own, which is returned, rather
/// than the run's (shared by every thread).
#[cfg(test)]
pub fn sounds_for_tests() -> Arc<Mutex<Sounds<Sound>>> {
    let own = Arc::new(Mutex::new(Sounds::new(cache::BOUND)));
    TEST_SOUNDS.with_borrow_mut(|s| *s = Some(own.clone()));
    own
}

/// The sounds kept decoded from earlier plays let go (review 6, shells
/// L1, proposed): where the game finds no voice to load (the announcer
/// off, its level None), none of them is asked for till a voice is
/// chosen again.
pub fn let_go_of_sounds() {
    let own = TEST_SOUNDS.with_borrow(Clone::clone);
    let sounds: &Mutex<Sounds<Sound>> = own.as_deref().unwrap_or(&SOUNDS);
    if let Ok(mut s) = sounds.lock() {
        s.clear();
    }
}

/// Tests: the sounds kept decoded now ([`SOUNDS`]), and their bytes.
#[cfg(any(test, feature = "test-hooks"))]
pub fn kept_sounds() -> (usize, usize) {
    let own = TEST_SOUNDS.with_borrow(Clone::clone);
    let sounds: &Mutex<Sounds<Sound>> = own.as_deref().unwrap_or(&SOUNDS);
    sounds.lock().map_or((0, 0), |s| (s.len(), s.bytes()))
}

/// A decoded sound's size in bytes: its samples, 32 bits each.
fn size(sound: &Sound) -> usize {
    sound.data.len() * std::mem::size_of::<f32>()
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
    /// A sound of a line, its rank among the line's asked for, from its
    /// file (its path in the announcer), and its tail
    /// (`ddi_library::announcer::tail`, measured on the thread); its take
    /// where a play's log names it ([`Takes::named`]).
    Sound(Line, usize, String, Sound, f64, Option<TakeId>),
    /// A replay's stored take found gone or changed as it was read
    /// (round EA, A2): what replaces it.
    Mend(kept::Mend),
    /// A sound, or every one, not read: in a word or two (`not found`,
    /// `not opened`, `not read`, `not decoded`), for the log, never what
    /// was said of it (a file's path may be in it).
    Failed(&'static str),
    /// Its script was stopped by the clock alone (round SF): not held
    /// against it; a voice kept for later is made again.
    Again,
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
/// loaded machine would have it ([`set_test_delay`]). Not in a player's
/// build (review 6, shells L3), nor the hooks below.
#[cfg(any(test, feature = "test-hooks"))]
static TEST_DELAY_MS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Tests: every voice's decode thread started from now on begins `ms`
/// later (0: at once), so a test that waits for the voice by counting
/// instead of asking ([`VoiceLoad::done`]) fails rather than passing by
/// luck.
#[cfg(any(test, feature = "test-hooks"))]
pub fn set_test_delay(ms: u64) {
    TEST_DELAY_MS.store(ms, std::sync::atomic::Ordering::Relaxed);
}

/// Tests: while set, every voice's decode thread waits before it begins
/// ([`hold_test_voices`]).
#[cfg(any(test, feature = "test-hooks"))]
static TEST_HOLD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Tests: from `on`, every voice's decode thread waits to begin until it
/// is called with `false`, so that a test has a voice's sounds come at a
/// moment of its choosing (after a play's end, review 5).
#[cfg(any(test, feature = "test-hooks"))]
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
        let test_sounds = TEST_SOUNDS.with_borrow(Clone::clone);
        // The sounds' lettings go as it begins: once they were let go
        // again, it keeps none of those it decodes (review 7).
        let since = test_sounds
            .as_deref()
            .unwrap_or(&SOUNDS)
            .lock()
            .map_or(0, |s| s.clears());
        // The player's choices for each announcer (its language), read
        // here: the game's language is this thread's.
        let params = ddi_ui::state::settings::Settings::cached()
            .announcer_params
            .clone();
        let game = ddi_l10n::current().tag.to_string();
        let _ = std::thread::Builder::new()
            .name("ddi-announcer".into())
            .spawn(move || {
                #[cfg(any(test, feature = "test-hooks"))]
                {
                    let delay = TEST_DELAY_MS.load(std::sync::atomic::Ordering::Relaxed);
                    if delay > 0 {
                        std::thread::sleep(std::time::Duration::from_millis(delay));
                    }
                    while TEST_HOLD.load(std::sync::atomic::Ordering::Relaxed) {
                        std::thread::sleep(std::time::Duration::from_millis(5));
                    }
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
                let bags: &Mutex<Bags> = test_bags.as_deref().unwrap_or(&BAGS);
                // The sounds kept from earlier plays, found by their take
                // and the rate (round EA, B7; round SC), an imported pack's
                // its own (review 7).
                let sounds: &Mutex<Sounds<Sound>> = test_sounds.as_deref().unwrap_or(&SOUNDS);
                let owner = cache::owner(&key);
                let plan = Plan::make(&takes, &key, &kept, of, |draw| match bags.lock() {
                    Ok(mut bags) => {
                        draw(&mut bags);
                        true
                    }
                    Err(_) => false,
                });
                let Some(plan) = plan else {
                    return;
                };
                if let Some(made) = plan.made.clone() {
                    let _ = tx.send(Arrived::Made(made));
                }
                // Its sounds still kept outlast what it decodes.
                if let Ok(mut s) = sounds.lock() {
                    let files = plan.wanted.iter().flat_map(|(_, f)| f.iter());
                    s.wanted(files.map(|f| f.as_str()), rate);
                }
                let _ = tx.send(Arrived::Turns(kept.bag_key()));
                if !kept.marks.is_empty() {
                    let _ = tx.send(Arrived::Marks(Box::new(kept.marks.clone())));
                }
                let _ = tx.send(Arrived::Expect(
                    plan.wanted.iter().map(|(l, f)| (*l, f.len())).collect(),
                ));
                // Each read and decoded in turn, a replay's stored takes
                // checked as each is read (round EA, A2).
                let mut reading = plan.reading();
                while let Some(job) = reading.next_job() {
                    let bytes = read(&job.file);
                    let arrived = match reading.read(&job, bytes.as_deref(), takes.named()) {
                        Read::Decode { id, take } => bytes
                            .ok_or("not read")
                            .and_then(|bytes| {
                                // Kept from an earlier play where its bytes
                                // are the same, else decoded and kept.
                                if let Some(kept) =
                                    sounds.lock().ok().and_then(|mut s| s.get(owner, &id, rate))
                                {
                                    return Ok(kept);
                                }
                                let s = crate::audio::decoder::sound(
                                    bytes,
                                    job.file.extension(),
                                    Default::default(),
                                    rate,
                                )
                                .map_err(|_| "not decoded")?;
                                let tail = tail(&s);
                                if let Ok(mut kept) = sounds.lock()
                                    && kept.clears() == since
                                {
                                    kept.put(owner, id, rate, s.clone(), tail, size(&s));
                                }
                                Ok((s, tail))
                            })
                            .map_or_else(Arrived::Failed, |(s, tail)| {
                                Arrived::Sound(
                                    job.line,
                                    job.rank,
                                    job.file.to_string(),
                                    s,
                                    tail,
                                    take,
                                )
                            }),
                        Read::Mend(m) => Arrived::Mend(m),
                        Read::Failed => Arrived::Failed("not read"),
                    };
                    // The play went: no more.
                    if tx.send(arrived).is_err() {
                        return;
                    }
                    if let Some(w) = &wake {
                        w();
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
                Ok(Arrived::Sound(line, rank, file, sound, tail, take)) => {
                    self.sounds += 1;
                    let mut voice = self.voice.borrow_mut();
                    voice.add_sound(line, Some(rank), Some(&file), take, sound, tail);
                }
                Ok(Arrived::Mend(mend)) => self.voice.borrow_mut().mend(&mend),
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

    /// A play's voice decoded, then another play's of the same announcer
    /// (its files, the player's choices, the level and the language the
    /// same, so the same takes): the second decodes none of the sounds
    /// the first did, and says them all (round EA, B7). Counted by the
    /// sounds decoded, never by how long it took.
    #[test]
    fn a_second_play_s_voice_decodes_none_of_the_sounds_kept() {
        let kept = super::sounds_for_tests();
        let load = || {
            super::seed_for_tests(7);
            let mut load = super::VoiceLoad::start(
                ddi_library::announcer::BUILT_IN.to_string(),
                Vec::new(),
                ddi_session::announcer::For::Play {
                    notes: 100,
                    ddi: true,
                },
                ddi_session::announcer::kept::Takes::Play,
                None,
                48_000,
                None,
            );
            finish(&mut load);
            load.sounds()
        };
        let first = load();
        let decoded = kept.lock().unwrap().decoded();
        assert!(
            first > 0 && decoded == first,
            "{first} sounds, {decoded} decoded"
        );
        let again = load();
        assert_eq!(again, first, "the second play's sounds");
        assert_eq!(
            kept.lock().unwrap().decoded(),
            decoded,
            "none decoded again"
        );
        let bytes = kept.lock().unwrap().bytes();
        assert!(
            bytes > 0 && bytes <= ddi_session::announcer::cache::BOUND,
            "{bytes}"
        );
    }

    /// A play's voice of announcer `key` in `folders` (the built-in one
    /// with none), its turns begun anew from the same seed, loaded to
    /// its last sound at 48 kHz on this thread's own sounds kept
    /// ([`super::sounds_for_tests`]): the sounds the play took in.
    fn play_voice(key: &str, folders: Vec<PathBuf>) -> usize {
        super::seed_for_tests(7);
        let mut load = super::VoiceLoad::start(
            key.to_string(),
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
        finish(&mut load);
        load.sounds()
    }

    /// The turns a test waits for a voice to load at most, a millisecond
    /// each: minutes, more than any working decode takes here.
    const TURNS: u32 = 300_000;

    /// `load` polled to its last sound, failing after [`TURNS`] turns
    /// (review 7: a decode that hangs fails the test, never holds the
    /// suite for ever).
    fn finish(load: &mut super::VoiceLoad) {
        finish_within(load, TURNS);
    }

    /// [`finish`] in `turns` turns at most.
    fn finish_within(load: &mut super::VoiceLoad, turns: u32) {
        for _ in 0..turns {
            if load.done() {
                return;
            }
            load.poll();
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        panic!("the voice did not load in {turns} turns");
    }

    /// Review 7: a voice that never loads (its thread held here) fails
    /// the wait for it, once its turns are spent.
    #[test]
    fn a_voice_that_never_loads_fails_the_wait() {
        super::hold_test_voices(true);
        let mut load = super::VoiceLoad::start(
            "song-folder:none 7a3c".into(),
            Vec::new(),
            ddi_session::announcer::For::Menu,
            ddi_session::announcer::kept::Takes::Run,
            None,
            48_000,
            None,
        );
        let waited = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            finish_within(&mut load, 20)
        }));
        super::hold_test_voices(false);
        assert!(waited.is_err(), "the wait gave up");
        finish(&mut load);
    }

    /// The game set up at the announcer's level `lines`, speaking
    /// `language` (this thread's settings and language alone).
    fn set_up(lines: ddi_ui::state::settings::AnnouncerLines, language: &str) {
        let mut s = ddi_ui::state::settings::Settings::default();
        s.set_lines(lines);
        s.save();
        assert!(ddi_l10n::set_language(language), "{language}");
    }

    type Kept = std::sync::Arc<
        std::sync::Mutex<ddi_session::announcer::cache::Sounds<crate::audio::Sound>>,
    >;

    /// The takes kept in `kept`, and how many sounds it decoded.
    fn kept_takes(kept: &Kept) -> (std::collections::HashSet<super::TakeId>, usize) {
        let k = kept.lock().unwrap();
        (k.takes().cloned().collect(), k.decoded())
    }

    /// The takes a play of the built-in announcer set up as `set_up`
    /// says decodes into sounds kept of its own (none kept before).
    fn takes_alone(
        lines: ddi_ui::state::settings::AnnouncerLines,
        language: &str,
    ) -> Vec<super::TakeId> {
        let kept = super::sounds_for_tests();
        set_up(lines, language);
        let n = play_voice(ddi_library::announcer::BUILT_IN, Vec::new());
        let (takes, decoded) = kept_takes(&kept);
        assert!(
            n > 0 && decoded == takes.len(),
            "{n} sounds, {decoded} decoded, {} kept",
            takes.len()
        );
        takes.into_iter().collect()
    }

    /// The built-in announcer played at set-up `first`, then at `second`
    /// with the sounds the first kept (round SC): the second decodes
    /// only the takes the first did not keep, and going back to the
    /// first decodes none. Counted by the sounds decoded, never by time.
    /// The takes the second asks for that the first did not.
    fn the_second_set_up_decodes_only_what_the_first_did_not_keep(
        first: (ddi_ui::state::settings::AnnouncerLines, &str),
        second: (ddi_ui::state::settings::AnnouncerLines, &str),
    ) -> usize {
        ddi_platform::storage::install(std::rc::Rc::new(
            ddi_platform::storage::MemoryStore::default(),
        ));
        let alone_first = takes_alone(first.0, first.1);
        let alone_second = takes_alone(second.0, second.1);
        let new = alone_second
            .iter()
            .filter(|t| !alone_first.contains(t))
            .count();
        let kept = super::sounds_for_tests();
        set_up(first.0, first.1);
        play_voice(ddi_library::announcer::BUILT_IN, Vec::new());
        let (_, after_first) = kept_takes(&kept);
        assert_eq!(after_first, alone_first.len(), "the first set-up's decodes");
        set_up(second.0, second.1);
        play_voice(ddi_library::announcer::BUILT_IN, Vec::new());
        let (takes, after_second) = kept_takes(&kept);
        assert_eq!(
            after_second - after_first,
            new,
            "the second set-up's decodes"
        );
        assert!(
            alone_first
                .iter()
                .chain(&alone_second)
                .all(|t| takes.contains(t)),
            "both set-ups' sounds kept"
        );
        set_up(first.0, first.1);
        play_voice(ddi_library::announcer::BUILT_IN, Vec::new());
        assert_eq!(
            kept_takes(&kept).1,
            after_second,
            "back to the first: none decoded"
        );
        new
    }

    /// Another level (round SC): what was kept is found.
    #[test]
    fn a_play_at_another_level_decodes_only_the_sounds_not_kept() {
        use ddi_ui::state::settings::AnnouncerLines;
        the_second_set_up_decodes_only_what_the_first_did_not_keep(
            (AnnouncerLines::Normal, "en"),
            (AnnouncerLines::Sparse, "en"),
        );
    }

    /// Another language (round SC): what was kept is found.
    #[test]
    fn a_play_in_another_language_decodes_only_the_sounds_not_kept() {
        use ddi_ui::state::settings::AnnouncerLines;
        let new = the_second_set_up_decodes_only_what_the_first_did_not_keep(
            (AnnouncerLines::Normal, "en"),
            (AnnouncerLines::Normal, "ja"),
        );
        assert!(new > 0, "the other language's files are other takes");
    }

    /// Two announcers in a song folder with a file of the same path each
    /// (round SC): where their bytes differ, two sounds; where they are
    /// the same, two as well since review 7 (an imported pack's sound is
    /// its own: one pack's file never stands for another's), each decoded
    /// once.
    #[test]
    fn two_announcers_files_of_one_path_are_two_sounds_whatever_their_bytes() {
        let clank = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/announcers/Clank/en");
        let first = |line: &str| sounds(&clank.join(line))[0].clone();
        let (ready, cleared, failed) = (
            first("gameplay ready"),
            first("gameplay cleared"),
            first("gameplay failed"),
        );
        let root = crate::library::tests::scratch("sc-two-packs-5e1a");
        for (pack, files) in [
            ("Same Path One 5e1a", [&ready, &cleared]),
            ("Same Path Two 5e1a", [&ready, &failed]),
        ] {
            for (line, from) in ["gameplay ready", "gameplay cleared"]
                .into_iter()
                .zip(files)
            {
                let dir = root.join("Announcers").join(pack).join(line);
                std::fs::create_dir_all(&dir).unwrap();
                std::fs::copy(from, dir.join("take.mp3")).unwrap();
            }
        }
        let folders = vec![root.clone()];
        let keys: Vec<String> = crate::library::announcers::found(&folders)
            .iter()
            .map(|a| a.key())
            .filter(|k| k.contains("5e1a"))
            .collect();
        assert_eq!(keys.len(), 2, "{keys:?}");
        let kept = super::sounds_for_tests();
        assert_eq!(play_voice(&keys[0], folders.clone()), 2);
        assert_eq!(kept_takes(&kept).1, 2);
        assert_eq!(play_voice(&keys[1], folders.clone()), 2);
        let (takes, decoded) = kept_takes(&kept);
        assert_eq!(decoded, 4, "the same file's sound decoded once a pack");
        // (Three takes: the same file's is one take, kept for each pack.)
        assert_eq!((takes.len(), kept.lock().unwrap().len()), (3, 4));
        // Each pack's again: decoded none.
        for key in &keys {
            assert_eq!(play_voice(key, folders.clone()), 2);
        }
        assert_eq!(kept_takes(&kept).1, 4);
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
