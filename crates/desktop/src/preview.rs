//! Song select's previews on desktop, as the web's
//! (`crates/web/src/select_preview.rs`): the selected song's preview plays,
//! looping, until another is selected. A selection starts its preview a
//! moment later (300 ms, once the wheel has settled); the decoder thread
//! reads the music from `#SAMPLESTART` for `#SAMPLELENGTH` (12 s when the
//! simfile gives none, 30 s at most), and it plays with the web's 0.5 s
//! fades in and out, again 0.6 s after it ends. No gesture is needed:
//! it starts as soon as it is decoded.
//!
//! The songs are the bundled ones, read from `assets/songs/`, and the
//! library's (`crate::library::preview_song`); the made-up songs of the
//! sample screens have no music.
//!
//! The [`Player`] also plays the developer screen's tone, the options'
//! volume sample, the chosen announcer's sample line
//! ([`Player::announce`]) and song select's lines
//! ([`Player::announce_menu`]), these on the voice's bus.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use ddi_library::announcer::{Asked, Line};
use ddi_session::announcer::MenuVoice;
use ddi_session::announcer::scene::director::{StagedVoice, Told};
use ddi_session::preview::{AGAIN_MS, FADE, LEAD, SETTLE_MS};
use ddi_ui::state::settings::Settings;

use crate::audio::decoder::Decoder;
use crate::audio::{Audio, Sound};

pub mod mix;

/// Wait after a selection before its preview loads.
const SETTLE: Duration = Duration::from_millis(SETTLE_MS as u64);
/// The pause between loops, seconds.
const AGAIN: f64 = AGAIN_MS as f64 / 1000.0;

/// A preview's music: its file (and its size and time, a file replaced
/// in place another), from, until, the rate it is decoded at and whose
/// decode an MP3 lines up with.
#[derive(Clone, PartialEq)]
struct ExcerptKey {
    file: PathBuf,
    made: Option<(u64, Option<std::time::SystemTime>)>,
    from: u64,
    until: u64,
    rate: u32,
    target: ddi_platform::mp3::Target,
}

/// The previews' sounds decoded this session (round S5C): the same
/// input decodes to the same samples, so a dial or a tile opened again
/// starts as soon as it is asked for. At most [`KEPT_EXCERPTS`] excerpts
/// and [`KEPT_LINES`] lines, the oldest let go first.
#[derive(Default)]
struct Kept {
    excerpts: Vec<(ExcerptKey, Sound)>,
    /// The lines, read on the announcer's thread, which looks here.
    lines: Arc<Mutex<Vec<(LineKey, Sound)>>>,
}

/// A line's file's bytes, its extension and the rate it is decoded at.
type LineKey = (Vec<u8>, Option<String>, u32);

/// The excerpts kept: a session sees a sample song or two.
const KEPT_EXCERPTS: usize = 2;
/// The lines kept: an announcer's parameter's tiles, a few lines each.
const KEPT_LINES: usize = 16;

fn keep_at_most<K, V>(list: &mut Vec<(K, V)>, key: K, value: V, most: usize) {
    if list.len() >= most {
        list.remove(0);
    }
    list.push((key, value));
}

/// A song's preview, from its simfile.
#[derive(Clone, Debug)]
pub struct PreviewSong {
    pub id: String,
    pub music: PathBuf,
    /// Seconds into the music, and how long.
    pub from: f64,
    pub length: f64,
    /// Whose decode an MP3 lines up with (a work's: Chrome's).
    pub target: ddi_platform::mp3::Target,
    /// `music` held in the cache folder while this is kept (a preview
    /// taken out of a zip: `crate::cache::hold`).
    pub held: Option<std::sync::Arc<crate::cache::Held>>,
}

impl PreviewSong {
    /// A bundled song's preview (`assets/songs/<id>/`), if it has music.
    pub fn bundled(id: &str) -> Option<PreviewSong> {
        let dir = crate::images::assets().join("songs").join(id);
        PreviewSong::from_dir(id, &dir)
    }

    /// The preview of the song in `dir` (its `.ssc`, else `.sm`).
    pub fn from_dir(id: &str, dir: &Path) -> Option<PreviewSong> {
        let files: Vec<PathBuf> = std::fs::read_dir(dir)
            .ok()?
            .flatten()
            .map(|e| e.path())
            .collect();
        let chart = ["ssc", "sm"].iter().find_map(|want| {
            files.iter().find(|p| {
                p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case(want))
            })
        })?;
        let ext = chart.extension()?.to_str()?.to_ascii_lowercase();
        let text = std::fs::read_to_string(chart).ok()?;
        let song = ddi_chart::formats::sm::parse_simfile(&text, &ext).ok()?;
        let music = dir.join(song.music.as_deref()?);
        Some(PreviewSong::of(
            id,
            music,
            song.preview_start,
            song.preview_length,
        ))
    }

    /// A preview of `music` from the simfile's `#SAMPLESTART` and
    /// `#SAMPLELENGTH` (the defaults where it gives none).
    pub fn of(id: &str, music: PathBuf, start: f64, length: f64) -> PreviewSong {
        PreviewSong {
            id: id.to_string(),
            music,
            from: start.max(0.0),
            length: ddi_session::preview::length(length),
            target: Default::default(),
            held: None,
        }
    }
}

/// A decoded preview.
struct Loaded {
    song: PreviewSong,
    sound: Sound,
}

/// What plays, and when it plays again.
struct Playing {
    id: String,
    again: Instant,
}

/// Previews and the shell's sounds.
pub struct Player {
    pub audio: Audio,
    decoder: Decoder,
    /// Finds a song's preview by id.
    find: fn(&str) -> Option<PreviewSong>,
    wanted: Option<String>,
    settle: Option<Instant>,
    job: Option<(u64, PreviewSong)>,
    loaded: Option<Loaded>,
    playing: Option<Playing>,
    /// The developer screen's tone, made once.
    tone: Option<Sound>,
    /// Stopped for a play ([`Player::pause`]): the wanted preview plays
    /// again when song select shows again ([`Player::resume`]).
    paused: bool,
    /// The announcer's sample line picked, read and decoded on a thread
    /// (its sound's path with it), its share of the volume and the
    /// announcer's key.
    voice: Option<(Picking, f32, String)>,
    /// Song select's lines of the announcer chosen, decoded when first
    /// asked for (plan `announcers`, step 5).
    menu: Option<(MenuVoice<Sound>, crate::play::voice::VoiceLoad)>,
    /// What the menu's lines are timed on.
    epoch: Instant,
    /// The announcer studio's voice, while its scene shows song select.
    staged: Option<StagedVoice<Sound>>,
    /// A chooser's or a dial's preview playing (round PX-B).
    mix: Option<mix::Mix>,
    /// What the previews' mixes gave the mixer, in order, for the record
    /// (`ddi_session::preview::mix::Mix::given`): the last
    /// `ddi_session::preview::mix::KEPT` lines.
    pub mixed: Vec<String>,
    /// The game's Volume last given to the master ([`Player::set_volume`]),
    /// for the record.
    volume: Option<f32>,
    /// The previews' sounds decoded this session, and the excerpt being
    /// decoded for them.
    kept: Kept,
    excerpt_job: Option<(u64, ExcerptKey)>,
}

pub type SharedPlayer = Rc<RefCell<Player>>;

/// Song select's line `found` said (round QL), as it is said: a record
/// of its line by the game's own name for it.
fn said_in_menu(found: Line) {
    ddi_log::debug!(
        target: "ddi::announcer",
        line = %ddi_session::said::line(&found.folder()),
        "song select's line said"
    );
}

/// Who is told of a line the studio's voice was asked for, the line, and
/// what spoke for it and for how long ([`Player::announce_menu`]).
pub type StagedLine = (Told, Line, Option<(Line, f64)>);

/// A sample line being picked and decoded on a thread: what it is (its
/// sound's path, else the announcer's key), then its sound, or what
/// failed in a word or two (as the web's sample says it,
/// `ddi_session::announcer::sample_not_played`) and its error.
type Picking = std::sync::mpsc::Receiver<(String, Result<Sound, (&'static str, String)>)>;

impl Player {
    /// On the default output at master volume `volume`.
    pub fn new(volume: f32) -> Player {
        Player::with(Audio::new(volume), PreviewSong::bundled)
    }

    pub fn with(mut audio: Audio, find: fn(&str) -> Option<PreviewSong>) -> Player {
        // The menus' sound goes where Settings says, as it is changed.
        audio.follow();
        Player {
            audio,
            decoder: Decoder::new(),
            find,
            wanted: None,
            settle: None,
            job: None,
            loaded: None,
            playing: None,
            tone: None,
            paused: false,
            voice: None,
            menu: None,
            epoch: Instant::now(),
            staged: None,
            mix: None,
            mixed: Vec::new(),
            volume: None,
            kept: Kept::default(),
            excerpt_job: None,
        }
    }

    /// A chooser's or a dial's preview (round PX-B): `scene` looping at
    /// `levels` from now, its music `song`'s preview from its start, its
    /// lines `line` (an announcer's sound); in place of the song preview
    /// and any preview before. `None`: what plays stopped. Whether it is
    /// on its way.
    pub fn preview(
        &mut self,
        scene: Option<ddi_ui::state::sound_preview::Scene>,
        levels: ddi_ui::state::sound_preview::Levels,
        song: Option<PreviewSong>,
        line: Option<(crate::library::announcers::DiskAnnouncer, LineAsk)>,
    ) -> bool {
        self.end_mix();
        let Some(scene) = scene else {
            return false;
        };
        self.close();
        let rate = self.audio.sample_rate();
        // The excerpt kept where it was decoded before, else decoded.
        let mut kept = None;
        let music = song.filter(|_| scene.music).and_then(|song| {
            // From where the scene puts its beats (round PX-D).
            let from = (song.from + scene.music_from).max(0.0);
            let until = from + scene.length;
            let key = ExcerptKey {
                made: std::fs::metadata(&song.music)
                    .ok()
                    .map(|m| (m.len(), m.modified().ok())),
                file: song.music.clone(),
                from: from.to_bits(),
                until: until.to_bits(),
                rate,
                target: song.target,
            };
            if let Some((_, sound)) = self.kept.excerpts.iter().find(|(k, _)| *k == key) {
                kept = Some(sound.clone());
                return None;
            }
            let id = self
                .decoder
                .decode_for(&song.music, from, Some(until), rate, song.target);
            self.excerpt_job = Some((id, key));
            Some(id)
        });
        let lines = self.kept.lines.clone();
        let line = line.map(|(a, ask)| {
            crate::os::background("ddi-announcer", None, move || {
                let sound = ask
                    .sound(&a)
                    .ok_or_else(|| "no line for these choices".to_string())?;
                a.reader().and_then(|r| {
                    let bytes = r.read(&a.name_in_reader(&sound))?;
                    // The same file's sound decoded before, else decoded.
                    let key = (bytes, sound.extension().map(str::to_string), rate);
                    let lock = || lines.lock().unwrap_or_else(PoisonError::into_inner);
                    if let Some((_, s)) = lock().iter().find(|(k, _)| *k == key) {
                        return Ok(s.clone());
                    }
                    let s = crate::audio::decoder::sound(
                        key.0.clone(),
                        key.1.as_deref(),
                        Default::default(),
                        rate,
                    )?;
                    keep_at_most(&mut lock(), key, s.clone(), KEPT_LINES);
                    Ok(s)
                })
            })
        });
        let mut m = mix::Mix::new(&mut self.audio, scene, levels, music, line);
        if let Some(sound) = kept {
            m.mix.music_in(Ok(sound));
        }
        self.mix = Some(m);
        true
    }

    /// A preview's excerpt decoded: faded at its ends once, as the web's
    /// is ([`sound_preview::fade_ends`](ddi_ui::state::sound_preview::fade_ends):
    /// each loop's seams make no click), and kept so for the next preview
    /// of it, which is never faded again.
    fn keep_excerpt(&mut self, done: &mut crate::audio::decoder::Done) {
        if let Some((_, key)) = self.excerpt_job.take_if(|(id, _)| *id == done.id)
            && let Ok(sound) = &mut done.result
        {
            fade_ends(sound);
            keep_at_most(&mut self.kept.excerpts, key, sound.clone(), KEPT_EXCERPTS);
        }
    }

    /// The preview playing follows `levels`.
    pub fn preview_levels(&mut self, levels: ddi_ui::state::sound_preview::Levels) {
        if let Some(m) = &mut self.mix {
            m.set_levels(&mut self.audio, levels);
        }
    }

    /// What is heard of the preview playing, if any.
    pub fn heard(&self) -> Option<ddi_ui::state::sound_preview::Heard> {
        self.mix.as_ref()?.heard(&self.audio)
    }

    /// The preview playing's record so far (what the mixer was given),
    /// with those before.
    pub fn given(&self) -> Vec<String> {
        let mut v = self.mixed.clone();
        if let Some(m) = &self.mix {
            v.extend(m.mix.given.iter().cloned());
            v.extend(m.mix.errors.iter().map(|e| format!("error {e}")));
        }
        v
    }

    /// The announcer studio's voice speaks song select's lines from now
    /// (`None`: the announcer chosen again).
    pub fn stage(&mut self, staged: Option<StagedVoice<Sound>>) {
        self.staged = staged;
    }

    /// What a play opening stops: the preview, a dial's or a chooser's
    /// preview ([`Player::pause`]) and what is said.
    pub fn hush(&mut self) {
        self.pause();
        self.audio.stop_all();
    }

    /// A dial's or a chooser's preview playing ends: its sounds stopped,
    /// its loops never scheduled again, its record kept.
    fn end_mix(&mut self) {
        if let Some(mut m) = self.mix.take() {
            m.stop(&mut self.audio);
            self.mixed.append(&mut m.mix.given);
            // Its last lines (round R4: kept all session).
            ddi_session::preview::mix::keep_last(&mut self.mixed);
        }
    }

    /// Song select's clock run on by `by` (tests: the lines said before
    /// over at once, as if that time had passed).
    #[doc(hidden)]
    pub fn run_menu_clock(&mut self, by: Duration) {
        if let Some(epoch) = self.epoch.checked_sub(by) {
            self.epoch = epoch;
        }
    }

    /// Song select's `asked` (`UiRequest::Announce`), where the announcer
    /// chosen has it (or the line it is asked with): its sounds decoded
    /// the first time (the line spoken once decoded, if that is soon), at
    /// its share of the volume. The studio's voice instead while it
    /// stages song select: who to tell, to be told outside this player's
    /// borrow.
    pub fn announce_menu(&mut self, asked: impl Into<Asked>) -> Option<StagedLine> {
        let asked = asked.into();
        let line = asked.line;
        if let Some(s) = self.staged.as_mut() {
            let told = s.told.clone();
            let found = s.voice.next_asked(asked).map(|(f, b)| (f, b.clone()));
            let volume = found.as_ref().map_or(s.share, |(f, _)| s.volume(*f));
            let spoke = found.map(|(found, sound)| {
                let at = self.audio.context_time() + LEAD;
                self.audio.play_voice_sound(&sound, at, volume);
                said_in_menu(found);
                (found, sound.duration())
            });
            return Some((told, line, spoke));
        }
        let settings = Settings::cached();
        let Some((key, values)) = settings.announcer_choice() else {
            // None to load: the sounds kept from earlier plays let go
            // (review 6, shells L1).
            crate::play::voice::let_go_of_sounds();
            return None;
        };
        // Loaded anew for another announcer or other choices of it.
        let voice_key =
            ddi_library::announcer::pool::voice_key(&key, &values, ddi_l10n::current().tag);
        // Made again where its script was stopped by the clock alone
        // (round SF: not held against it).
        if self
            .menu
            .as_ref()
            .is_none_or(|(m, load)| m.key() != voice_key || load.again())
        {
            let load = crate::play::voice::VoiceLoad::start(
                key,
                crate::library::all_folders(),
                ddi_session::announcer::For::Menu,
                ddi_session::announcer::kept::Takes::Run,
                None,
                self.audio.sample_rate(),
                None,
            );
            self.menu = Some((MenuVoice::new(voice_key, load.voice.clone()), load));
        }
        let now = self.epoch.elapsed().as_secs_f64();
        let said = self.menu.as_mut().map(|(m, load)| {
            load.poll();
            m.ask(asked, now, |s: &Sound| s.duration())
        });
        self.speak_menu(said, settings.announcer_volume);
        None
    }

    /// What song select's voice asks now ([`ddi_session::announcer::
    /// MenuSaid`]): the line it cuts faded out (the start's comment over
    /// the intro), the line found spoken at `share` of the volume.
    fn speak_menu(&mut self, said: Option<ddi_session::announcer::MenuSaid<Sound>>, share: f32) {
        let Some(said) = said else {
            return;
        };
        if let Some((id, seconds)) = said.cut {
            ddi_platform::AudioBackend::stop(&mut self.audio, id, seconds);
        }
        let Some((found, sound)) = said.say else {
            return;
        };
        let at = self.audio.context_time() + LEAD;
        let id = self.audio.play_voice_sound(&sound, at, share);
        if let Some((m, _)) = self.menu.as_mut() {
            m.started(id);
        }
        said_in_menu(found);
    }

    /// Speaks the line `ask` names (one of its sounds, or the one its
    /// choices pick, [`resolve_line`]) of announcer `a` at `share` of the
    /// volume, once picked, read and decoded on a thread (a pack's script
    /// never run on the window's); a line asked for meanwhile replaces it.
    pub fn announce(
        &mut self,
        a: &crate::library::announcers::DiskAnnouncer,
        ask: LineAsk,
        share: f32,
    ) {
        let a = a.clone();
        let key = a.key();
        let rate = self.audio.sample_rate();
        let rx = crate::os::background("ddi-announcer", None, move || {
            let Some(sound) = ask.sound(&a) else {
                return (a.key(), Err(("no sound", "no line for these choices".to_string())));
            };
            let read = a
                .reader()
                .and_then(|r| r.read(&a.name_in_reader(&sound)))
                .map_err(|e| ("not read", e))
                .and_then(|bytes| {
                    crate::audio::decoder::sound(bytes, sound.extension(), Default::default(), rate)
                        .map_err(|e| ("not decoded", e))
                });
            (sound.to_string(), read)
        });
        self.voice = Some((rx, share, key));
    }

    /// The song shown changed (`None`: none): what plays changes after
    /// a moment.
    pub fn select(&mut self, id: Option<&str>) {
        if self.wanted.as_deref() == id {
            return;
        }
        self.stop();
        self.wanted = id.map(str::to_string);
        self.loaded = None;
        self.job = None;
        self.settle = id.map(|_| Instant::now() + SETTLE);
    }

    /// A library revision changed beneath the selected id. Future preview
    /// playback must decode its new immutable path, even if the id is stable.
    pub fn invalidate(&mut self, ids: &[String]) {
        if self.wanted.as_ref().is_some_and(|id| ids.contains(id)) {
            self.stop();
            self.loaded = None;
            self.job = None;
            self.settle = Some(Instant::now() + SETTLE);
        }
    }

    /// The wanted song's preview may be found now (it was being made
    /// ready on a thread, `crate::library::preview_song`): looked for
    /// again unless it plays or decodes.
    pub fn refind(&mut self) {
        if self.wanted.is_some()
            && self.loaded.is_none()
            && self.job.is_none()
            && self.settle.is_none()
        {
            self.settle = Some(Instant::now());
        }
    }

    /// Stops what plays (the preview stays wanted, and plays again
    /// after its pause); an announcer's line speaks on.
    pub fn stop(&mut self) {
        if self.playing.take().is_some() {
            self.audio.stop_music();
        }
    }

    /// A play starts: what plays stops, until [`Player::resume`]; a
    /// dial's or a chooser's preview ends (whenever a play starts, by any
    /// route, nothing of a preview sounds).
    pub fn pause(&mut self) {
        self.stop();
        self.paused = true;
        self.job = None;
        self.settle = None;
        self.end_mix();
    }

    /// Whether a play paused the preview (and nothing resumed it yet).
    pub fn paused(&self) -> bool {
        self.paused
    }

    /// Song select shows again (after a play's results, its prompt let
    /// go): the wanted song's preview plays again, at once when it is
    /// decoded.
    pub fn resume(&mut self) {
        if !std::mem::take(&mut self.paused) || self.playing.is_some() {
            return;
        }
        let ready = self
            .loaded
            .as_ref()
            .is_some_and(|l| self.wanted.as_deref() == Some(l.song.id.as_str()));
        if ready {
            self.replay();
        } else if self.wanted.is_some() && self.job.is_none() {
            self.settle = Some(Instant::now());
        }
    }

    /// Nothing wanted, nothing playing.
    pub fn close(&mut self) {
        self.select(None);
    }

    pub fn set_volume(&mut self, volume: f32) {
        self.volume = Some(volume);
        self.audio.set_master_volume(volume);
    }

    /// The game's Volume last given to the master (none yet: the one it
    /// was opened with), for the record.
    pub fn volume(&self) -> Option<f32> {
        self.volume
    }

    /// The options' volume sample: song `id`'s preview at `volume`, at
    /// once (`play`), or stopped; whether it plays now.
    pub fn sample(&mut self, id: &str, play: bool, volume: f32) -> bool {
        if !play {
            self.close();
            return false;
        }
        self.paused = false;
        self.set_volume(volume);
        self.select(Some(id));
        self.settle = Some(Instant::now());
        (self.find)(id).is_some()
    }

    /// Moves things on: the settle wait, the decode, the loops, the
    /// device. When to call again (`None`: on the next event).
    pub fn tick(&mut self) -> Option<Instant> {
        if self.audio.tick() && self.audio.info().is_some() {
            // The device in (`Audio::deferred`), opened again after it
            // failed, or sound moved to another output: the preview that
            // played into nothing meanwhile, or on the stream gone,
            // starts again, and so does a dial's or a chooser's. (With no
            // output at all, tried again every second, there is nothing to
            // start it on.)
            self.loaded = None;
            self.playing = None;
            self.refind();
            if let Some(m) = &mut self.mix {
                m.mix.start_over();
            }
        }
        let now = Instant::now();
        // Looked at again soon while the device is being opened.
        let opening =
            (self.audio.pending() || self.audio.looking()).then(|| now + Duration::from_millis(50));
        if let Some((rx, share, key)) = &self.voice {
            match rx.try_recv() {
                Ok((label, Ok(sound))) => {
                    let at = self.audio.context_time() + LEAD;
                    self.audio.play_voice_sound(&sound, at, *share);
                    // Said as it is said (round QL): its line alone, never
                    // its sound's file, which a person named.
                    ddi_log::debug!(
                        target: "ddi::announcer",
                        line = %ddi_session::said::line(&label),
                        "the announcer's sample said"
                    );
                    self.voice = None;
                }
                Ok((_, Err((kind, _)))) => {
                    ddi_session::announcer::sample_not_played(key, kind);
                    self.voice = None;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.voice = None,
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        // Song select's line waiting for its sound, while it is due.
        if let Some((m, load)) = self.menu.as_mut().filter(|(m, _)| m.waiting()) {
            load.poll();
            let said = m.poll(now.duration_since(self.epoch).as_secs_f64(), |s: &Sound| {
                s.duration()
            });
            self.speak_menu(Some(said), Settings::cached().announcer_volume);
        }
        // While a line decodes, soon again.
        let waiting = self.voice.is_some() || self.menu.as_ref().is_some_and(|(m, _)| m.waiting());
        let voice = waiting.then(|| now + Duration::from_millis(8));
        if self.paused {
            // A play paused the song's preview; a dial's may play on
            // (Settings over a play's results).
            if self.mix.is_some() {
                while let Some(mut done) = self.decoder.poll() {
                    self.keep_excerpt(&mut done);
                    if let Some(m) = &mut self.mix {
                        m.decoded(done.id, &done.result);
                    }
                }
                if let Some(m) = &mut self.mix {
                    m.tick(&mut self.audio);
                }
                let soon = now + Duration::from_millis(8);
                return Some(voice.map_or(soon, |v| v.min(soon)));
            }
            return voice;
        }
        if let Some(at) = self.settle {
            if now < at {
                return Some(at);
            }
            self.settle = None;
            if let Some(song) = self.wanted.as_deref().and_then(self.find) {
                let id = self.decoder.decode_for(
                    &song.music,
                    song.from,
                    Some(song.from + song.length),
                    self.audio.sample_rate(),
                    song.target,
                );
                self.job = Some((id, song));
            }
        }
        while let Some(mut done) = self.decoder.poll() {
            self.keep_excerpt(&mut done);
            if self
                .mix
                .as_mut()
                .is_some_and(|m| m.decoded(done.id, &done.result))
            {
                continue;
            }
            let Some((id, song)) = self.job.take_if(|(id, _)| *id == done.id) else {
                continue;
            };
            let _ = id;
            match done.result {
                Ok(sound) => {
                    ddi_log::debug!(
                        target: "ddi::audio",
                        song = %ddi_session::said::song(&song.id),
                        took_ms = (done.took.as_secs_f64() * 1000.0).round(),
                        "song select's preview music decoded"
                    );
                    self.loaded = Some(Loaded { song, sound });
                    self.replay();
                }
                Err(e) => {
                    // As the web says it (`select_preview.rs`).
                    ddi_log::warn!(
                        target: "ddi::audio",
                        error = %ddi_session::said::other(&e),
                        "song select's preview music was not decoded"
                    );
                }
            }
        }
        if let Some(p) = &self.playing
            && now >= p.again
        {
            self.playing = None;
            self.replay();
        }
        let mut next = self.playing.as_ref().map(|p| p.again);
        // A preview: its line's decode and its loops, often.
        if let Some(m) = &mut self.mix {
            m.tick(&mut self.audio);
            let soon = now + Duration::from_millis(if m.waiting() { 8 } else { 100 });
            next = Some(next.map_or(soon, |n| n.min(soon)));
        }
        if let Some(v) = voice {
            next = Some(next.map_or(v, |n| n.min(v)));
        }
        if self.decoder.busy() {
            let soon = now + Duration::from_millis(8);
            next = Some(next.map_or(soon, |n| n.min(soon)));
        }
        // The device is looked at once a second: a stream that failed,
        // or no device at all, is tried again.
        let check = opening.unwrap_or(now + Duration::from_secs(1));
        Some(next.map_or(check, |n| n.min(check)))
    }

    /// Plays the decoded preview from its start, with its fades.
    fn replay(&mut self) {
        let Some(l) = &self.loaded else { return };
        if self.wanted.as_deref() != Some(l.song.id.as_str()) {
            return;
        }
        let length = l.sound.duration();
        if length <= 0.0 {
            return;
        }
        let start = self.audio.context_time() + LEAD;
        let end = start + length.max(2.0 * FADE);
        let id = self.audio.play_sound(&l.sound, start, 0.0, 0.0);
        self.audio.gain_at(id, 0.0, start);
        self.audio.gain_ramp(id, 1.0, start + FADE);
        self.audio.gain_at(id, 1.0, end - FADE);
        self.audio.gain_ramp(id, 0.0, end);
        self.audio.stop_at(id, Some(end));
        self.playing = Some(Playing {
            id: l.song.id.clone(),
            again: Instant::now() + Duration::from_secs_f64(end - start + AGAIN - LEAD),
        });
    }

    /// A preview is wanted and on its way (settling, decoding): not
    /// playing yet, nor paused for a play, nor failed.
    pub fn loading(&self) -> bool {
        !self.paused && self.playing.is_none() && (self.settle.is_some() || self.job.is_some())
    }

    /// The song wanted and the one playing.
    pub fn status(&self) -> (Option<&str>, Option<&str>) {
        (
            self.wanted.as_deref(),
            self.playing.as_ref().map(|p| p.id.as_str()),
        )
    }

    /// The developer screen's tone: 0.2 s of 880 Hz, 5 ms in, then
    /// fading, peaking at −14 dBFS (the web's), through the master.
    pub fn beep(&mut self) {
        if self.tone.is_none() {
            let rate = 48_000;
            let n = rate as usize / 5;
            let samples: Vec<f32> = (0..n)
                .map(|i| {
                    let t = i as f32 / rate as f32;
                    let envelope = (t / 0.005).min(1.0) * (-t * 18.0).exp();
                    (t * 880.0 * std::f32::consts::TAU).sin() * 0.2 * envelope
                })
                .collect();
            self.tone = self.audio.buffer_from_pcm(vec![samples], rate).ok();
        }
        if let Some(tone) = &self.tone {
            let at = self.audio.context_time();
            self.audio.play_sound(tone, at, 0.0, 1.0);
        }
    }
}

/// `sound` faded in and out at its ends in its samples (in place where
/// nothing else holds it yet, else a copy of its own).
fn fade_ends(sound: &mut Sound) {
    if Arc::get_mut(sound).is_none() {
        *sound = Arc::new(crate::audio::Pcm {
            rate: sound.rate,
            channels: sound.channels,
            data: sound.data.clone(),
        });
    }
    let Some(pcm) = Arc::get_mut(sound) else {
        return;
    };
    let (channels, rate) = (usize::from(pcm.channels), f64::from(pcm.rate));
    ddi_ui::state::sound_preview::fade_ends(&mut pcm.data, channels, rate);
}

/// A preview's line: one of an announcer's sounds, or the one its
/// choices pick ([`resolve_line`]), picked on the line's own thread with
/// its decode, so that a pack's script never runs on the window's (a
/// dial opened, a parameter's tile focused).
pub enum LineAsk {
    Sound(ddi_library::path::RelPathBuf),
    Chosen {
        values: ddi_ui::state::settings::Values,
        lang: String,
        pick: usize,
    },
}

impl LineAsk {
    /// The sound of `a` it names, its choices resolved on this thread (a
    /// line's own: [`Hold::Own`](ddi_library::announcer::script::Hold)).
    fn sound(
        self,
        a: &crate::library::announcers::DiskAnnouncer,
    ) -> Option<ddi_library::path::RelPathBuf> {
        match self {
            LineAsk::Sound(sound) => Some(sound),
            LineAsk::Chosen { values, lang, pick } => resolve_line(
                a,
                &values,
                &lang,
                pick,
                ddi_library::announcer::script::Hold::Own,
            ),
        }
    }
}

thread_local! {
    static RESOLVED_HERE: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// TESTS ONLY: how many preview lines this thread picked by resolving an
/// announcer's choices ([`resolve_line`]): the window's thread picks none.
pub fn resolved_on_this_thread() -> u64 {
    RESOLVED_HERE.get()
}

/// The line of announcer `a` its choices `values` pick for language
/// `lang` (the `pick`th sample), its pack's script holding this thread as
/// `hold` says.
pub fn resolve_line(
    a: &crate::library::announcers::DiskAnnouncer,
    values: &ddi_ui::state::settings::Values,
    lang: &str,
    pick: usize,
    hold: ddi_library::announcer::script::Hold,
) -> Option<ddi_library::path::RelPathBuf> {
    RESOLVED_HERE.set(RESOLVED_HERE.get() + 1);
    let (kept, _) = a.kept.resolve_holding(values, lang, hold);
    kept.sample(pick).map(|s| s.to_rel_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Round BP: the built-in announcer's Language tiles, as the window
    /// resolves each one's line ([`resolve_line`], the scene's values as
    /// Settings makes them): its intro in each voice, Same as game
    /// language the game's own, Mixed either.
    #[test]
    fn the_built_in_announcer_says_its_intro_in_each_language() {
        use ddi_library::announcer::pool::{LANGUAGE, MIXED};
        use ddi_library::announcer::script::Hold;
        use ddi_ui::state::settings::{ParamValue, Values};
        let all = crate::library::announcers::bundled();
        let a = all.iter().find(|a| a.key() == ddi_library::announcer::BUILT_IN).expect("the built-in announcer");
        assert!(a.kept.offered(&Values::new(), "en").said_in_each);
        let chosen = |v: &str| Values::from([(LANGUAGE.to_string(), ParamValue::Text(v.into()))]);
        let said = |values: &Values, lang: &str| {
            let f = resolve_line(a, values, lang, 0, Hold::Own).expect("a line");
            f.as_str().to_string()
        };
        for (values, game, voice) in [
            (Values::new(), "en", "en"),
            (Values::new(), "ja", "ja"),
            (chosen("en"), "ja", "en"),
            (chosen("ja"), "en", "ja"),
        ] {
            let f = said(&values, game);
            assert!(f.starts_with(&format!("{voice}/select music intro/")), "{values:?} {game}: {f}");
        }
        let mixed = said(&chosen(MIXED), "en");
        assert!(
            ["en", "ja"].iter().any(|v| mixed.starts_with(&format!("{v}/select music intro/"))),
            "{mixed}"
        );
    }

    #[test]
    fn an_announcers_sample_line_is_read_decoded_and_spoken() {
        let dir = std::env::temp_dir()
            .join("ddi-library-tests")
            .join(format!("announce-sample-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        // 0.1 s of a 16-bit mono WAV.
        let samples: Vec<f32> = (0..4_800)
            .map(|i| ((i % 48) - 24) as f32 * 600.0 / 32767.0)
            .collect();
        let wav = ddi_library::wav::write(&[samples], 48_000);
        for line in ["gameplay ready", "gameplay failed", "select music intro"] {
            let at = dir.join("Announcers/Voice").join(line);
            std::fs::create_dir_all(&at).unwrap();
            std::fs::write(at.join("a.wav"), &wav).unwrap();
        }
        let found = crate::library::announcers::in_folder(&dir);
        let a = &found[0];
        let sound = a.kept.sample(0).unwrap();
        assert_eq!(sound.as_str(), "select music intro/a.wav");
        let mut p = Player::with(Audio::silent(0.8), PreviewSong::bundled);
        // What it says, as records (round QL): its line, never its file.
        let cap = ddi_log::testing::capture("debug");
        p.announce(a, LineAsk::Sound(sound.to_rel_path_buf()), 0.5);
        let until = Instant::now() + Duration::from_secs(10);
        while p.voice.is_some() && Instant::now() < until {
            p.tick();
            std::thread::sleep(Duration::from_millis(5));
        }
        let said: Vec<_> = cap
            .records()
            .iter()
            .map(|r| (r.message.clone(), ddi_log::testing::text(r, "line")))
            .collect();
        assert_eq!(
            said,
            [("the announcer's sample said".to_string(), Some("select music intro".to_string()))]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The volumes' preview (round PX-B): the sample song's excerpt and
    /// an announcer's line scheduled on the audio clock, loop after loop,
    /// at the levels given; what is heard read from the clock and the
    /// samples handed over; the levels followed; all of it stopped. No
    /// device: what the mixer was given is read instead.
    #[test]
    fn a_preview_loops_the_music_with_a_line_over_it_and_says_what_is_heard() {
        use ddi_ui::state::sound_preview::{Levels, Track, mix};
        let dir = std::env::temp_dir()
            .join("ddi-library-tests")
            .join(format!("preview-mix-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        // A loud 0.5 s line.
        let samples: Vec<f32> = (0..24_000)
            .map(|i| if i % 48 < 24 { 0.5 } else { -0.5 })
            .collect();
        let wav = ddi_library::wav::write(&[samples], 48_000);
        let at = dir.join("Announcers/Voice/gameplay ready");
        std::fs::create_dir_all(&at).unwrap();
        std::fs::write(at.join("a.wav"), &wav).unwrap();
        let found = crate::library::announcers::in_folder(&dir);
        let a = found[0].clone();
        let line = a.kept.sample(0).unwrap().to_rel_path_buf();
        let mut p = Player::with(Audio::silent(0.8), PreviewSong::bundled);
        let levels = Levels {
            volume: 0.5,
            voice: 0.25,
        };
        let song = PreviewSong::bundled("sweeteners");
        assert!(p.preview(Some(mix()), levels, song, Some((a, LineAsk::Sound(line)))));
        let until = Instant::now() + Duration::from_secs(30);
        while p.heard().is_none() && Instant::now() < until {
            p.tick();
            std::thread::sleep(Duration::from_millis(5));
        }
        let heard = p.heard().expect("heard once in");
        let given = p.given();
        assert_eq!(given[0], "mix master 0.500", "{given:?}");
        let music = given
            .iter()
            .find(|l| l.starts_with("loop 0 music"))
            .expect("the music");
        assert!(music.contains("for 8.000"), "{music}");
        let line = given
            .iter()
            .find(|l| l.starts_with("loop 0 line"))
            .expect("the line");
        assert!(
            line.contains("(+1.500) for 0.500 gain 0.250 on the voice's bus"),
            "{line}"
        );
        assert!(heard.at >= 0.0 && heard.at < 8.0);
        // The waves are the samples handed over: the line from 1.5 s.
        assert!(heard.waves.level(Track::Voice, 1.7, 0.0) > 0.45);
        assert_eq!(heard.waves.level(Track::Voice, 1.0, 0.0), 0.0);
        assert!(
            heard.waves.music.iter().any(|&v| v > 0.05),
            "the music's samples"
        );
        // The levels followed.
        p.preview_levels(Levels {
            volume: 0.25,
            voice: 0.25,
        });
        p.preview_levels(Levels {
            volume: 0.25,
            voice: 1.0,
        });
        let given = p.given();
        assert!(given.iter().any(|l| l == "master 0.250"), "{given:?}");
        assert!(given.iter().any(|l| l == "voice 1.000"), "{given:?}");
        assert_eq!(p.heard().unwrap().levels.voice, 1.0);
        // The next loop is scheduled a second before it starts.
        let start = Instant::now();
        while !p.given().iter().any(|l| l.starts_with("loop 1 music")) {
            assert!(start.elapsed() < Duration::from_secs(20), "{:?}", p.given());
            p.tick();
            std::thread::sleep(Duration::from_millis(20));
        }
        p.preview(None, levels, None, None);
        assert!(p.heard().is_none());
        assert_eq!(p.given().last().map(String::as_str), Some("stopped"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A preview opened again (round S5C, efficiency 2): its excerpt and
    /// its line decoded once for the session, the second asking the
    /// decoder nothing, and what it gives the mixer the same, the same
    /// samples heard.
    #[test]
    fn a_preview_opened_again_decodes_nothing_again() {
        use ddi_ui::state::sound_preview::{Levels, Track, mix};
        let dir = std::env::temp_dir()
            .join("ddi-library-tests")
            .join(format!("preview-kept-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let samples: Vec<f32> = (0..24_000)
            .map(|i| if i % 48 < 24 { 0.5 } else { -0.5 })
            .collect();
        let at = dir.join("Announcers/Voice/gameplay ready");
        std::fs::create_dir_all(&at).unwrap();
        std::fs::write(
            at.join("a.wav"),
            ddi_library::wav::write(&[samples], 48_000),
        )
        .unwrap();
        let a = crate::library::announcers::in_folder(&dir)[0].clone();
        let line = a.kept.sample(0).unwrap().to_rel_path_buf();
        let mut p = Player::with(Audio::silent(0.8), PreviewSong::bundled);
        let levels = Levels {
            volume: 0.5,
            voice: 0.25,
        };
        // Its record, the times made the loop's, and its waves.
        let play = |p: &mut Player| {
            let ask = Some((a.clone(), LineAsk::Sound(line.clone())));
            assert!(p.preview(Some(mix()), levels, PreviewSong::bundled("sweeteners"), ask));
            let asked = p.excerpt_job.is_some();
            let until = Instant::now() + Duration::from_secs(30);
            while p.heard().is_none() && Instant::now() < until {
                p.tick();
                std::thread::sleep(Duration::from_millis(5));
            }
            let heard = p.heard().expect("heard");
            let given = p.mix.as_ref().unwrap().mix.given.clone();
            let start: f64 = given[1]
                .split(" at ")
                .nth(1)
                .unwrap()
                .split(' ')
                .next()
                .unwrap()
                .parse()
                .unwrap();
            let given: Vec<String> = given
                .iter()
                .map(|l| match l.split_once(" at ") {
                    Some((head, rest)) => {
                        let (t, tail) = rest.split_once(' ').unwrap();
                        format!("{head} at {:.3} {tail}", t.parse::<f64>().unwrap() - start)
                    }
                    None => l.clone(),
                })
                .collect();
            p.preview(None, levels, None, None);
            (
                asked,
                given,
                heard.waves.level(Track::Voice, 1.7, 0.0),
                heard.waves.music.clone(),
            )
        };
        let first = play(&mut p);
        let second = play(&mut p);
        assert!(first.0, "the first decoded");
        assert!(!second.0, "the second asked the decoder nothing");
        assert_eq!(first.1, second.1);
        assert_eq!(
            (first.2, &first.3),
            (second.2, &second.3),
            "the same samples"
        );
        assert_eq!(
            (p.kept.excerpts.len(), p.kept.lines.lock().unwrap().len()),
            (1, 1)
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A play opening hushes everything (review 3, settings-sound-motion
    /// F7): a dial's or a chooser's preview playing then ends with the
    /// rest, never scheduling its next loop after the sounds were stopped.
    #[test]
    fn a_hush_ends_a_dials_preview_too() {
        use ddi_ui::state::sound_preview::{Levels, mix};
        let mut p = Player::with(Audio::silent(0.8), PreviewSong::bundled);
        let levels = Levels {
            volume: 0.5,
            voice: 0.25,
        };
        assert!(p.preview(Some(mix()), levels, PreviewSong::bundled("sweeteners"), None));
        let until = Instant::now() + Duration::from_secs(30);
        while p.heard().is_none() && Instant::now() < until {
            p.tick();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(p.heard().is_some(), "heard once in");
        p.hush();
        assert!(p.heard().is_none(), "the preview gone with the rest");
        let given = p.given().len();
        for _ in 0..20 {
            p.tick();
        }
        assert_eq!(p.given().len(), given, "{:?}", p.given());
    }

    /// A play starting by any route (`pause`: song select hidden, the
    /// start menu's choice, a play's mode) ends a dial's or a chooser's
    /// preview as a hush does: nothing scheduled after, nothing again.
    #[test]
    fn a_pause_ends_a_dials_preview_too() {
        use ddi_ui::state::sound_preview::{Levels, mix};
        let mut p = Player::with(Audio::silent(0.8), PreviewSong::bundled);
        let levels = Levels {
            volume: 0.5,
            voice: 0.25,
        };
        assert!(p.preview(
            Some(mix()),
            levels,
            PreviewSong::bundled("sweeteners"),
            None
        ));
        let until = Instant::now() + Duration::from_secs(30);
        while p.heard().is_none() && Instant::now() < until {
            p.tick();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(p.heard().is_some(), "heard once in");
        p.pause();
        assert!(
            p.heard().is_none(),
            "the preview ended with the play's start"
        );
        assert_eq!(p.given().last().map(String::as_str), Some("stopped"));
        let given = p.given().len();
        for _ in 0..20 {
            p.tick();
        }
        assert_eq!(p.given().len(), given, "{:?}", p.given());
        assert!(p.mix.is_none());
    }

    /// The excerpt a dial's preview plays is faded at its ends once, as
    /// it is decoded (round DS: as the web's), and handed over so, its
    /// gain never ramped; a preview opened again is handed the excerpt
    /// kept, never faded twice.
    #[test]
    fn a_previews_excerpt_is_faded_once() {
        use ddi_ui::state::sound_preview::{Levels, fade_ends, mix};
        let dir = std::env::temp_dir()
            .join("ddi-library-tests")
            .join(format!("preview-faded-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // 12 s of a constant.
        let music = dir.join("constant.wav");
        let wav = ddi_library::wav::write(&[vec![0.5; 48_000 * 12]], 48_000);
        std::fs::write(&music, wav).unwrap();
        let song = PreviewSong::of("constant", music, 0.0, 12.0);
        let mut p = Player::with(Audio::silent(0.8), PreviewSong::bundled);
        let levels = Levels {
            volume: 0.5,
            voice: 0.25,
        };
        let mut handed = || {
            assert!(p.preview(Some(mix()), levels, Some(song.clone()), None));
            let until = Instant::now() + Duration::from_secs(30);
            while p.heard().is_none() && Instant::now() < until {
                p.tick();
                std::thread::sleep(Duration::from_millis(5));
            }
            let m = p.mix.as_ref().expect("the preview");
            let given = m.mix.given.clone();
            let music = m.mix.music().expect("the music handed over").clone();
            p.preview(None, levels, None, None);
            (music, given)
        };
        let (first, given) = handed();
        let (second, again) = handed();
        let loop_0 = |l: &String| l.starts_with("loop 0 music at ") && l.ends_with(" for 8.000 gain 1.000");
        assert!(given.iter().any(loop_0), "{given:?}");
        assert_eq!(given.len(), again.len());
        // The constant, each end a straight line from nothing over FADE.
        let level = first.data[first.data.len() / 2];
        assert!(level > 0.45, "{level}");
        let mut want = vec![level; first.data.len()];
        fade_ends(&mut want, usize::from(first.channels), f64::from(first.rate));
        assert_eq!(first.data[0], 0.0);
        assert!(first.data == want, "faded once");
        assert!(Arc::ptr_eq(&first, &second), "the excerpt kept handed again");
        assert!(second.data == want, "never faded twice");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Sound moved to the output chosen in Settings: the preview that
    /// played on the one left starts again there.
    #[test]
    fn a_preview_starts_again_on_the_output_chosen() {
        use crate::audio::outputs_tests::{HEADSET, SPEAKERS, menus, output, system};
        use ddi_ui::state::settings::Settings;
        let made = system(&[SPEAKERS, HEADSET], None);
        let mut p = Player::with(menus(&made), PreviewSong::bundled);
        let until = |p: &mut Player, done: fn(&Player) -> bool| {
            while !done(p) {
                p.tick();
                std::thread::sleep(Duration::from_millis(1));
            }
        };
        p.select(Some("sweeteners"));
        until(&mut p, |p| p.playing.is_some());
        let mut s = Settings::load();
        s.sound_output = Some(output(&HEADSET));
        s.save();
        p.audio.settings_changed();
        until(&mut p, |p| p.audio.info().unwrap().device == HEADSET.name);
        assert!(p.playing.is_none() && p.job.is_some());
        until(&mut p, |p| p.playing.is_some());
        assert_eq!(p.loaded.as_ref().unwrap().sound.rate, p.audio.sample_rate());
    }

    /// The stream it played on failed and was opened again: the preview
    /// starts again there at once, decoded for it, not at its next loop.
    /// With no output at all, tried again every second, nothing is decoded
    /// meanwhile, and it starts on the one that comes.
    #[test]
    fn a_preview_starts_again_once_its_stream_is_opened_again() {
        use crate::audio::outputs_tests::{HEADSET, SPEAKERS, due, menus, system};
        let made = system(&[SPEAKERS, HEADSET], Some(&HEADSET));
        let mut p = Player::with(menus(&made), PreviewSong::bundled);
        // The sound it plays, once it plays.
        let played = |p: &mut Player| {
            while p.playing.is_none() {
                p.tick();
                std::thread::sleep(Duration::from_millis(1));
            }
            p.loaded.as_ref().expect("decoded").sound.clone()
        };
        // The next second's look at the output.
        let second = |p: &mut Player| {
            due(&mut p.audio);
            p.tick();
        };
        p.select(Some("sweeteners"));
        let mut sound = played(&mut p);
        // The headset goes (on the speakers from here), then the speakers'
        // stream alone fails (opened again there).
        made.unplug(&HEADSET);
        for _ in 0..2 {
            made.fail();
            second(&mut p);
            assert_eq!(p.audio.info().unwrap().device, SPEAKERS.name);
            let again = played(&mut p);
            assert!(!Arc::ptr_eq(&sound, &again), "started again");
            assert_eq!(again.rate, p.audio.sample_rate());
            sound = again;
        }
        // No output left: nothing to start it on.
        made.unplug(&SPEAKERS);
        made.fail();
        for _ in 0..3 {
            second(&mut p);
            assert!(p.audio.info().is_none());
            assert!(!p.loading());
            assert!(Arc::ptr_eq(&sound, &played(&mut p)), "nothing decoded");
        }
        made.plug(&SPEAKERS);
        second(&mut p);
        assert_eq!(p.audio.info().unwrap().device, SPEAKERS.name);
        assert!(!Arc::ptr_eq(&sound, &played(&mut p)), "started on it");
    }

    /// The same of a dial's preview, song select's stopped under it: from
    /// its first loop, at the level it has now, on the stream opened after
    /// its own failed, on another output, and on the one that comes after
    /// none at all.
    #[test]
    fn a_dials_preview_starts_again_once_its_stream_is_opened_again() {
        use crate::audio::outputs_tests::{HEADSET, SPEAKERS, due, menus, system};
        use ddi_ui::state::sound_preview::{Levels, mix};
        let made = system(&[SPEAKERS, HEADSET], Some(&HEADSET));
        let mut p = Player::with(menus(&made), PreviewSong::bundled);
        let mut levels = Levels {
            volume: 0.5,
            voice: 0.25,
        };
        let song = PreviewSong::bundled("sweeteners");
        assert!(p.preview(Some(mix()), levels, song, None));
        // When each first loop's music was given to the mixer.
        let starts = |p: &Player| -> Vec<f64> {
            p.given()
                .iter()
                .filter_map(|l| {
                    l.strip_prefix("loop 0 music at ")?
                        .split(' ')
                        .next()?
                        .parse()
                        .ok()
                })
                .collect()
        };
        while starts(&p).is_empty() {
            p.tick();
            std::thread::sleep(Duration::from_millis(1));
        }
        levels.volume = 0.25;
        p.preview_levels(levels);
        // The next second's look at the output, and what started in it:
        // nothing before it.
        let started = |p: &mut Player| {
            let before = starts(p).len();
            let at = p.audio.context_time();
            due(&mut p.audio);
            p.tick();
            let after = starts(p);
            // (The record keeps milliseconds.)
            assert!(
                after[before..].iter().all(|&t| t > at - 0.001),
                "{after:?} from {at}"
            );
            after.len() - before
        };
        made.unplug(&HEADSET);
        for _ in 0..2 {
            made.fail();
            assert_eq!(started(&mut p), 1, "{:?}", p.given());
            assert_eq!(p.audio.info().unwrap().device, SPEAKERS.name);
            while p.heard().is_none() {
                p.tick();
                std::thread::sleep(Duration::from_millis(1));
            }
            assert_eq!(p.heard().unwrap().levels.volume, 0.25);
        }
        made.unplug(&SPEAKERS);
        made.fail();
        for _ in 0..3 {
            assert_eq!(started(&mut p), 0, "no output to start it on");
        }
        made.plug(&SPEAKERS);
        assert_eq!(started(&mut p), 1, "{:?}", p.given());
        assert!(p.playing.is_none(), "song select's stays stopped");
    }

    /// A dial's preview asked while the device is still being opened
    /// (round DS-A: `Audio::deferred`) starts once it is in, from its
    /// first loop, nothing scheduled into the device meanwhile.
    #[test]
    fn a_preview_asked_while_the_device_opens_starts_once_it_is_in() {
        use ddi_ui::state::sound_preview::{Levels, mix};
        let (audio, open) = Audio::opening_for_tests(0.8);
        let mut p = Player::with(audio, PreviewSong::bundled);
        let levels = Levels {
            volume: 0.5,
            voice: 0.25,
        };
        assert!(p.preview(
            Some(mix()),
            levels,
            PreviewSong::bundled("sweeteners"),
            None
        ));
        // The music decoded meanwhile, the device still not in.
        let until = Instant::now() + Duration::from_secs(30);
        while p.mix.as_ref().is_some_and(|m| m.waiting()) && Instant::now() < until {
            p.tick();
            std::thread::sleep(Duration::from_millis(5));
        }
        for _ in 0..20 {
            p.tick();
            std::thread::sleep(Duration::from_millis(5));
        }
        let given = p.given();
        assert!(!given.iter().any(|l| l.starts_with("loop")), "{given:?}");
        assert!(p.heard().is_none());
        open();
        let at = p.audio.context_time();
        let until = Instant::now() + Duration::from_secs(10);
        while !p.given().iter().any(|l| l.starts_with("loop 0 music")) {
            assert!(Instant::now() < until, "{:?}", p.given());
            p.tick();
            std::thread::sleep(Duration::from_millis(5));
        }
        let given = p.given();
        let music = given.iter().find(|l| l.starts_with("loop 0 music")).unwrap();
        let t0: f64 = music
            .trim_start_matches("loop 0 music at ")
            .split(' ')
            .next()
            .unwrap()
            .parse()
            .unwrap();
        assert!(t0 >= at, "{music} from {at}");
    }

    #[test]
    fn leaving_during_settle_or_decode_cannot_start_a_preview() {
        for decoding in [false, true] {
            let mut p = Player::with(Audio::silent(0.0), PreviewSong::bundled);
            p.select(Some("sweeteners"));
            if decoding {
                p.settle = Some(Instant::now());
                p.tick();
            }
            p.pause();
            p.invalidate(&["sweeteners".into()]);
            p.refind();
            for _ in 0..10 {
                p.tick();
            }
            assert!(p.paused());
            assert!(p.playing.is_none());
            assert!(p.job.is_none());
        }
    }

    #[test]
    fn a_replaced_selected_song_restarts_its_preview_without_changing_pause() {
        let mut p = Player::with(Audio::silent(0.0), PreviewSong::bundled);
        p.select(Some("replacement-test"));
        p.pause();
        p.settle = None;
        p.invalidate(&["other-song".into()]);
        assert!(p.settle.is_none());
        p.invalidate(&["replacement-test".into()]);
        assert!(p.settle.is_some());
        assert_eq!(p.wanted.as_deref(), Some("replacement-test"));
        assert!(p.paused);
    }

    #[test]
    fn bundled_songs_have_previews() {
        for id in [
            "beatucada",
            "into-my-dream",
            "some-things-must",
            "sweeteners",
        ] {
            let p = PreviewSong::bundled(id).unwrap_or_else(|| panic!("{id}"));
            assert!(p.music.is_file(), "{}", p.music.display());
            assert!(
                p.length > 1.0 && p.length <= ddi_session::preview::MAX_LENGTH,
                "{id}: {}",
                p.length
            );
            assert!(p.from >= 0.0);
        }
        assert!(PreviewSong::bundled("not-a-song").is_none());
    }

    #[test]
    fn a_selection_settles_then_decodes_then_plays() {
        let cap = ddi_log::testing::capture("debug");
        let mut p = Player::with(Audio::silent(0.8), PreviewSong::bundled);
        p.select(Some("sweeteners"));
        assert_eq!(p.status(), (Some("sweeteners"), None));
        // Settling: nothing yet.
        assert!(p.tick().is_some());
        assert!(p.job.is_none());
        std::thread::sleep(SETTLE);
        let start = Instant::now();
        while p.playing.is_none() {
            p.tick();
            assert!(start.elapsed() < Duration::from_secs(30), "never played");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(p.status(), (Some("sweeteners"), Some("sweeteners")));
        // Said as a record (round QL): the song by its id, how long.
        let records = cap.records();
        let decoded = records
            .iter()
            .find(|r| r.message == "song select's preview music decoded")
            .unwrap_or_else(|| panic!("{records:#?}"));
        assert_eq!(decoded.target, "ddi::audio");
        assert_eq!(ddi_log::testing::text(decoded, "song").as_deref(), Some("sweeteners"));
        let took: f64 = ddi_log::testing::text(decoded, "took_ms").unwrap().parse().unwrap();
        assert!(took < 20_000.0);
        let len = p.loaded.as_ref().unwrap().sound.duration();
        let song = PreviewSong::bundled("sweeteners").unwrap();
        assert!((len - song.length).abs() < 0.01, "{len}");
        // Another selection stops it.
        p.select(Some("beatucada"));
        assert_eq!(p.status(), (Some("beatucada"), None));
        p.close();
        assert_eq!(p.status(), (None, None));
    }

    #[test]
    fn a_play_pauses_the_preview_and_song_select_plays_it_again() {
        let mut p = Player::with(Audio::silent(0.8), PreviewSong::bundled);
        p.select(Some("sweeteners"));
        let start = Instant::now();
        while p.playing.is_none() {
            p.tick();
            assert!(start.elapsed() < Duration::from_secs(30), "never played");
            std::thread::sleep(Duration::from_millis(5));
        }
        // A play: silence, and it stays so while the play runs.
        p.pause();
        assert!(p.paused());
        assert_eq!(p.status(), (Some("sweeteners"), None));
        for _ in 0..5 {
            p.tick();
        }
        assert_eq!(p.status(), (Some("sweeteners"), None));
        // Back on song select: the same song's preview, at once (no
        // selection needed).
        p.resume();
        assert!(!p.paused());
        assert_eq!(p.status(), (Some("sweeteners"), Some("sweeteners")));
    }
}
