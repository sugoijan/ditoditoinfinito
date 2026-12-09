//! Sound previews a chooser or a dial plays (round PX-B,
//! `docs/plans/ui-levels.md`, section 27): a loop of a bundled song's
//! music with the announcer's lines and the game's own event sounds (the
//! assist clap, the mine sound) at given moments of it, played by each
//! shell on its audio clock while a dial or a tile is shown, and what is
//! heard of it now, for the pictures that follow it.
//!
//! - A [`Scene`] says what plays: how long its loop is, and each sound at
//!   its second of the loop ([`Cue`]). The music runs the whole loop.
//! - [`Levels`]: the game's Volume (the master's gain; muted is 0) and the
//!   announcer's share of it, followed live as a dial moves.
//! - Each shell plays a scene (desktop's `crate::preview`, the web's
//!   `crate::sound_preview`) and, while it plays, answers [`heard`] through
//!   the listener it installs ([`listen`]): the second of the loop heard
//!   now (by its audio clock, the output's latency taken off: the picture
//!   follows what is heard, as a play's does) and the [`Waves`] of what it
//!   plays, made from the very samples it handed its mixer.
//! - A picture reads [`heard`] each frame; where nothing plays (the sound
//!   refused, not decoded yet, reduced motion) it gets `None` and rests.
//! - Each sound's outline (round PX-F, [`outline`]): the loudest each of
//!   its bands is over the whole of it, read once from its own samples by
//!   the spectrum's transform, a share each time it is asked for, and kept
//!   for the session, whether it plays or not. The shells hand over each
//!   preview's waves as they make them ([`made`], whether or not its
//!   context runs) and the game's own sounds as Settings opens
//!   ([`made_part`]).
//!
//! Nothing here plays a sound: the shells do. Pure, natively tested.

use std::cell::RefCell;
use std::rc::Rc;

/// What a cue plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    /// A line of the announcer chosen, on the voice's bus (its share of
    /// the volume).
    Line,
    /// The assist clap (`ddi_session::sounds::clap`).
    Clap,
    /// The mine sound (`ddi_session::sounds::mine`).
    Mine,
}

/// A sound at a second of the loop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cue {
    pub at: f64,
    pub part: Part,
}

/// A preview: a loop of `length` seconds of the music (a bundled song's
/// preview from its start, faded in and out at the loop's ends) and the
/// cues over it.
#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    /// What it is, for the record (`__DDI_DEBUG`, the desktop's log).
    pub name: &'static str,
    pub length: f64,
    /// Whether the music plays under the cues.
    pub music: bool,
    /// Where the music's loop starts, seconds from the song's preview
    /// start (before it where negative): a tile's scene puts its notes on
    /// the music's beats so (round PX-D).
    pub music_from: f64,
    pub cues: Vec<Cue>,
    /// The announcer's choices its line is said with, in place of the
    /// player's stored ones (round LR: an announcer's parameter's tile,
    /// its value set); `None`, as the player has them.
    pub voice: Option<crate::state::settings::Values>,
    /// The announcer's take its line is (a path of the pack's files),
    /// said whatever the choices pick (round PN: an announcer's tag's
    /// tile, one of its own takes); `None`, a line the choices pick.
    pub take: Option<String>,
}

/// The music fades in and out at the loop's ends over this (seconds), so
/// that its seam makes no click.
pub const FADE: f64 = 0.08;

/// The volumes' preview: eight seconds of the music, the announcer saying
/// a line a second and a half in (heard against the music, as in a play).
pub fn mix() -> Scene {
    Scene {
        name: "mix",
        length: 8.0,
        music: true,
        music_from: 0.0,
        cues: vec![Cue {
            at: 1.5,
            part: Part::Line,
        }],
        voice: None,
        take: None,
    }
}

/// The cues of `scene` as each loop plays them, with what each plays
/// (`length` of each part's sound, `None` where the shell has none): a line
/// only once the line before it has ended (the voice says one at a time),
/// a part without its sound left out. Both shells schedule these.
pub fn plays(scene: &Scene, length: impl Fn(Part) -> Option<f64>) -> Vec<(f64, Part)> {
    let mut out = Vec::new();
    let mut voice_free = f64::NEG_INFINITY;
    for c in &scene.cues {
        let Some(l) = length(c.part) else { continue };
        if c.part == Part::Line {
            if c.at < voice_free {
                continue;
            }
            voice_free = c.at + l;
        }
        out.push((c.at, c.part));
    }
    out
}

/// The first loop to schedule now, of a loop whose second 0 plays at
/// context time `start`, `length` long, `scheduled` of them scheduled so
/// far: those already over at `now` passed over (a frame long late, the
/// page or the window held up), so that a stall never schedules the loops
/// it missed all at once. The loop playing now is joined part-way
/// ([`joined`]).
pub fn first_due(start: f64, length: f64, scheduled: u64, now: f64) -> u64 {
    if length <= 0.0 || now <= start {
        return scheduled;
    }
    scheduled.max(((now - start) / length).floor() as u64)
}

/// Where a sound of a loop due at context time `when` is started at
/// `now`: at `when`, from its start, while that is still to come; at
/// `now`, `now − when` into it, for a loop joined part-way. A shell leaves
/// a cue out that is due before now (a clap or a line late is out of its
/// place) and joins the music.
pub fn joined(when: f64, now: f64) -> (f64, f64) {
    if when >= now { (when, 0.0) } else { (now, now - when) }
}

/// The music's samples (interleaved over `channels`, at `rate`) faded in
/// and out over [`FADE`] at the loop's ends, so that each loop's seam
/// makes no click: the shells hand the mixer the excerpt so.
pub fn fade_ends(samples: &mut [f32], channels: usize, rate: f64) {
    let channels = channels.max(1);
    let frames = samples.len() / channels;
    let n = ((FADE * rate) as usize).min(frames / 2);
    for i in 0..n {
        let g = i as f32 / n as f32;
        for c in 0..channels {
            samples[i * channels + c] *= g;
            samples[(frames - 1 - i) * channels + c] *= g;
        }
    }
}

/// The levels a preview plays at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Levels {
    /// The game's Volume (the master's gain, 0 to 1; muted is 0).
    pub volume: f32,
    /// The announcer's share of it (0 to 1).
    pub voice: f32,
}

/// What a preview plays, before its levels: each part's mean square in
/// each [`Waves::BIN`] of the loop (the music, the voice, and the event
/// sounds; sounds on one track add), from the samples the shell's mixer
/// is handed, and those samples themselves, each track's mixed to one
/// channel at [`Waves::rate`] round the loop, for its spectrum
/// ([`Analysis`], round PX-D). Its root ([`Waves::level`]) is the sound's
/// RMS, which follows the beat as the ear does.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Waves {
    pub length: f64,
    pub music: Vec<f32>,
    pub voice: Vec<f32>,
    pub events: Vec<f32>,
    /// The samples' rate: the first sound's (both shells hand their mixer
    /// every sound at the output's rate; another is read at the nearest
    /// sample).
    pub rate: f64,
    /// Each track's samples round the loop (music, voice, events), empty
    /// where nothing plays on it.
    pub samples: [Vec<f32>; 3],
}

/// Which track of [`Waves`] a sound goes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Track {
    Music,
    Voice,
    Events,
}

impl Track {
    fn index(self) -> usize {
        match self {
            Track::Music => 0,
            Track::Voice => 1,
            Track::Events => 2,
        }
    }
}

impl Waves {
    /// Seconds a bin.
    pub const BIN: f64 = 0.01;

    /// Empty peaks for a loop of `length` seconds.
    pub fn new(length: f64) -> Waves {
        let n = (length / Self::BIN).ceil().max(1.0) as usize;
        Waves {
            length,
            music: vec![0.0; n],
            voice: vec![0.0; n],
            events: vec![0.0; n],
            rate: 0.0,
            samples: Default::default(),
        }
    }

    /// Whether a sound of track `t` was added.
    pub fn has(&self, t: Track) -> bool {
        !self.samples[t.index()].is_empty()
    }

    fn track(&mut self, t: Track) -> &mut Vec<f32> {
        match t {
            Track::Music => &mut self.music,
            Track::Voice => &mut self.voice,
            Track::Events => &mut self.events,
        }
    }

    /// A sound of `frames` frames at `rate` Hz starting `at` seconds into
    /// the loop, its samples interleaved over `channels` (`gain` its own
    /// gain on its track), cut at the loop's end.
    pub fn add(&mut self, track: Track, at: f64, samples: &[f32], channels: usize, rate: f64, gain: f32) {
        let channels = channels.max(1);
        if rate <= 0.0 {
            return;
        }
        if self.rate <= 0.0 {
            self.rate = rate;
        }
        let per = 1.0 / (Self::BIN * rate) as f32;
        let bins = self.track(track);
        let n = bins.len();
        for (i, frame) in samples.chunks(channels).enumerate() {
            let t = at + i as f64 / rate;
            if t < 0.0 {
                continue;
            }
            let b = (t / Self::BIN) as usize;
            if b >= n {
                break;
            }
            let x = frame.iter().sum::<f32>() / frame.len() as f32 * gain;
            bins[b] += x * x * per;
        }
        // Its samples at the waves' rate, round the loop (none past its
        // end: a loop's sounds are cut there).
        let own = self.rate;
        let len = (self.length * own).ceil().max(1.0) as usize;
        let frames = samples.len() / channels;
        let kept = &mut self.samples[track.index()];
        if kept.is_empty() {
            *kept = vec![0.0; len];
        }
        let first = (at * own).round().max(0.0) as usize;
        for (j, kept) in kept.iter_mut().enumerate().take(len).skip(first) {
            let i = ((j as f64 / own - at) * rate).round();
            if i < 0.0 {
                continue;
            }
            let i = i as usize;
            if i >= frames {
                break;
            }
            let frame = &samples[i * channels..(i + 1) * channels];
            *kept += frame.iter().sum::<f32>() / channels as f32 * gain;
        }
    }

    /// `track`'s RMS at loop second `t` (round the loop) over the bins
    /// within `smooth` seconds each way.
    pub fn level(&self, track: Track, t: f64, smooth: f64) -> f32 {
        let bins = match track {
            Track::Music => &self.music,
            Track::Voice => &self.voice,
            Track::Events => &self.events,
        };
        let n = bins.len();
        if n == 0 {
            return 0.0;
        }
        let reach = (smooth / Self::BIN).round().max(0.0) as isize;
        let at = (t.rem_euclid(self.length.max(Self::BIN)) / Self::BIN) as isize;
        let sum: f32 = (-reach..=reach)
            .map(|d| bins[(at + d).rem_euclid(n as isize) as usize])
            .sum();
        (sum / (2 * reach + 1) as f32).sqrt()
    }
}

/// What a preview plays now, as heard.
#[derive(Clone, Debug, PartialEq)]
pub struct Heard {
    pub scene: &'static str,
    /// The loop's second heard now.
    pub at: f64,
    pub levels: Levels,
    pub waves: Rc<Waves>,
}

impl Heard {
    /// The gain `track` is heard at (the master's and the voice's share).
    pub fn gain(&self, track: Track) -> f32 {
        match track {
            Track::Voice => self.levels.volume * self.levels.voice,
            _ => self.levels.volume,
        }
    }

    /// `track`'s level heard `ago` seconds before now (its RMS times its
    /// gain; 0 to 1 and over).
    pub fn level(&self, track: Track, ago: f64) -> f32 {
        self.waves.level(track, self.at - ago, 0.02) * self.gain(track)
    }
}

/// A level as a picture shows it: its decibels over the range a picture
/// draws (−54 dB to 0) as a share, 0 for silence.
pub fn shown(level: f32) -> f32 {
    if level <= 0.0 {
        return 0.0;
    }
    ((20.0 * level.log10() + RANGE_DB) / RANGE_DB).clamp(0.0, 1.0)
}

/// The decibels a picture's height spans.
pub const RANGE_DB: f32 = 54.0;

/// The frequency bands a spectrum shows (round PX-D): from
/// [`LOWEST_HZ`] to [`HIGHEST_HZ`], each a [`BAND_RATIO`] wider than the
/// one before (a logarithmic scale, as music is heard).
pub const BANDS: usize = 24;
pub const LOWEST_HZ: f64 = 40.0;
pub const HIGHEST_HZ: f64 = 16_000.0;

/// The decibels a spectrum's lines span (silence to the picture's edge).
pub const SPECTRUM_DB: f32 = 60.0;

/// A band's level brought up by this many decibels a doubling of its
/// frequency from 1 kHz, so that music, whose energy falls by about as
/// much an octave, reads level across the picture.
pub const TILT_DB: f32 = 3.0;

/// A band's mean square at 0 dB on the picture's scale: a band this loud
/// fills it (a little under full scale: a loud band of music reaches
/// most of the way up).
pub const FULL_BAND: f32 = 0.05;

/// The steps an outline is read at (seconds): under half the transform's
/// window, so that a short sound's loudest moment is caught (round PX-F).
pub const OUTLINE_HOP: f64 = 0.01;

/// The hops an outline reads each time it is asked for, until it is whole
/// (a frame's share of its work: an outline of an eight-second loop is
/// whole after some thirty-four asks).
pub const OUTLINE_STEP: usize = 24;

/// Band `k`'s frequencies, lowest and highest (Hz).
pub fn band_edges(k: usize) -> (f64, f64) {
    let r = (HIGHEST_HZ / LOWEST_HZ).powf(1.0 / BANDS as f64);
    (LOWEST_HZ * r.powi(k as i32), LOWEST_HZ * r.powi(k as i32 + 1))
}

/// A band's mean square as a spectrum shows it, `k` its band: its
/// decibels (tilted, [`TILT_DB`]) over [`SPECTRUM_DB`] as a share, 0 for
/// silence.
pub fn band_shown(k: usize, ms: f32) -> f32 {
    if ms <= 0.0 {
        return 0.0;
    }
    let (lo, hi) = band_edges(k);
    let octaves = ((lo * hi).sqrt() / 1000.0).log2() as f32;
    let db = 10.0 * (ms / FULL_BAND).log10() + TILT_DB * octaves;
    ((db + SPECTRUM_DB) / SPECTRUM_DB).clamp(0.0, 1.0)
}

/// The transform a spectrum is read by: [`ddi_library::fft::RealFft`] of
/// `n` samples (about 40 ms) under a Hann window, and each band's bins.
struct Transform {
    rate: f64,
    fft: ddi_library::fft::RealFft,
    window: Vec<f32>,
    /// Each band's bins, `[from, to)`.
    bins: [(usize, usize); BANDS],
    /// The mean square of a sine of amplitude one times this is its power
    /// over its band's bins: `2 / (n Σ w²)`.
    scale: f32,
}

impl Transform {
    fn new(rate: f64) -> Transform {
        let n = if rate > 32_000.0 { 2048 } else { 1024 };
        let window: Vec<f32> = (0..n)
            .map(|i| (0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n as f64).cos()) as f32)
            .collect();
        let sum: f32 = window.iter().map(|w| w * w).sum();
        let df = rate / n as f64;
        let mut bins = [(0, 0); BANDS];
        let mut end = 1;
        for (k, b) in bins.iter_mut().enumerate() {
            let (lo, hi) = band_edges(k);
            let from = ((lo / df).ceil() as usize).max(end);
            let to = ((hi / df).ceil() as usize).max(from + 1).min(n / 2 + 1);
            *b = (from.min(to), to);
            end = to;
        }
        Transform {
            rate,
            fft: ddi_library::fft::RealFft::new(n),
            window,
            bins,
            scale: 2.0 / (n as f32 * sum),
        }
    }

    /// The bands' mean squares of `samples` (round the loop) about sample
    /// `at`, into `out`.
    fn bands(&mut self, samples: &[f32], at: isize, out: &mut [f32; BANDS]) {
        let len = samples.len() as isize;
        if len == 0 {
            *out = [0.0; BANDS];
            return;
        }
        let n = self.window.len();
        let first = at - n as isize / 2;
        let window = &self.window;
        self.fft
            .run(|i| samples[(first + i as isize).rem_euclid(len) as usize] * window[i]);
        for (k, &(from, to)) in self.bins.iter().enumerate() {
            out[k] = (from..to).map(|b| self.fft.power(b)).sum::<f32>() * self.scale;
        }
    }
}

/// The spectrum of what a preview plays as heard (round PX-D): each
/// track's bands from its own samples about the second heard. A function
/// of the waves, the second and the levels alone, so a picture of a given
/// second is always the same and a test can pin it. Its transform is made
/// once; a frame allocates nothing.
#[derive(Default)]
pub struct Analysis {
    transform: Option<Transform>,
    scratch: [f32; BANDS],
}

impl Analysis {
    pub fn new() -> Analysis {
        Analysis::default()
    }

    /// `track`'s spectrum as `heard`: each band's share of the picture's
    /// half height now (`now`), at the level the track is heard at
    /// ([`Heard::gain`]; muted, nothing).
    pub fn bands(&mut self, heard: &Heard, track: Track, now: &mut [f32; BANDS]) {
        let waves = &heard.waves;
        *now = [0.0; BANDS];
        let samples = &waves.samples[track.index()];
        let gain = heard.gain(track);
        if samples.is_empty() || waves.rate <= 0.0 || gain <= 0.0 {
            return;
        }
        if self.transform.as_ref().is_none_or(|t| t.rate != waves.rate) {
            self.transform = Some(Transform::new(waves.rate));
        }
        let Some(t) = self.transform.as_mut() else {
            return;
        };
        let g2 = gain * gain;
        t.bands(samples, (heard.at * waves.rate).round() as isize, &mut self.scratch);
        for k in 0..BANDS {
            now[k] = band_shown(k, self.scratch[k] * g2);
        }
    }
}

/// A sound whose outline is kept (round PX-F): the loudest each band of
/// it is over the whole of it, read once from its own samples and kept
/// for the session, whether it plays or not.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Sound {
    /// The music of a loop: where it starts in the song's preview and how
    /// long it is, in milliseconds (a scene's [`Scene::music_from`] and
    /// [`Scene::length`]).
    Music { from_ms: i64, length_ms: i64 },
    /// The announcer's line a preview says.
    Line,
    /// One of the game's own sounds (the clap, the mine sound).
    Part(Part),
}

impl Sound {
    /// The music of `scene`'s loop.
    pub fn music_of(scene: &Scene) -> Sound {
        Sound::Music {
            from_ms: (scene.music_from * 1000.0).round() as i64,
            length_ms: (scene.length * 1000.0).round() as i64,
        }
    }
}

/// The samples an outline is read from.
#[derive(Clone)]
enum Samples {
    /// A track of a preview's waves.
    Track(Rc<Waves>, usize),
    /// A sound of its own, silence round it.
    Own(Rc<[f32]>),
}

impl Samples {
    fn get(&self) -> &[f32] {
        match self {
            Samples::Track(w, t) => &w.samples[*t],
            Samples::Own(s) => s,
        }
    }
}

/// An outline being read, then whole.
struct Outline {
    /// What it is read from, let go once whole.
    samples: Option<Samples>,
    /// The samples' fingerprint ([`print`]): a line said again known.
    print: u64,
    rate: f64,
    /// The hops read so far, and the loudest each band was at them.
    next: usize,
    most: [f32; BANDS],
    whole: bool,
}

thread_local! {
    static OUTLINES: RefCell<Vec<(Sound, Outline)>> = const { RefCell::new(Vec::new()) };
    static OUTLINE_TRANSFORM: RefCell<Option<Transform>> = const { RefCell::new(None) };
}

/// A shell made `waves` for `scene` (whether or not it is heard): each of
/// its sounds kept for its outline, its music, its line and the game's
/// sound its cues play. A sound already kept stays as it is (the same
/// sound, the same outline), but a line, which a new preview may change.
pub fn made(scene: &Scene, waves: &Rc<Waves>) {
    if waves.rate <= 0.0 {
        return;
    }
    let part = scene.cues.iter().map(|c| c.part).find(|&p| p != Part::Line);
    for (track, sound) in [
        (Track::Music, scene.music.then(|| Sound::music_of(scene))),
        (Track::Voice, Some(Sound::Line)),
        (Track::Events, part.map(Sound::Part)),
    ] {
        let Some(sound) = sound else { continue };
        if !waves.has(track) {
            continue;
        }
        keep(sound, Samples::Track(waves.clone(), track.index()), waves.rate);
    }
}

/// A shell made one of the game's sounds, `part`, at `rate` (one channel):
/// kept for its outline (the first one made; the same sound each time),
/// read whole now.
pub fn made_part(part: Part, samples: &[f32], rate: f64) {
    if rate <= 0.0 || OUTLINES.with_borrow(|o| o.iter().any(|(s, _)| *s == Sound::Part(part))) {
        return;
    }
    // Silence round it, as its track has it: no window reads round its
    // end into its start.
    let pad = 4096;
    let mut own = vec![0.0f32; samples.len() + 2 * pad];
    own[pad..pad + samples.len()].copy_from_slice(samples);
    keep(Sound::Part(part), Samples::Own(own.into()), rate);
    // A short sound read whole at once (some forty hops, about a
    // millisecond): a card drawn once has it from the start.
    outline_now(&Sound::Part(part));
}

fn keep(sound: Sound, samples: Samples, rate: f64) {
    OUTLINES.with_borrow_mut(|o| {
        if let Some((_, kept)) = o.iter_mut().find(|(s, _)| *s == sound) {
            // The same sound: kept as it is, its samples not read. A line
            // another preview says instead: read again.
            if sound != Sound::Line {
                return;
            }
            if kept.rate != rate || kept.print != print(samples.get()) {
                *kept = fresh(samples, rate);
            }
            return;
        }
        o.push((sound, fresh(samples, rate)));
    });
}

/// A fingerprint of `samples` (FNV-1a over their bits and their count).
fn print(samples: &[f32]) -> u64 {
    #[cfg(test)]
    tests::PRINTS.set(tests::PRINTS.get() + 1);
    let mut h = 0xcbf2_9ce4_8422_2325u64 ^ samples.len() as u64;
    for v in samples {
        h = (h ^ u64::from(v.to_bits())).wrapping_mul(0x0100_0000_01b3);
    }
    h
}

fn fresh(samples: Samples, rate: f64) -> Outline {
    Outline {
        print: print(samples.get()),
        samples: Some(samples),
        rate,
        next: 0,
        most: [0.0; BANDS],
        whole: false,
    }
}

/// `sound`'s outline: the loudest mean square each of its bands reaches
/// over the whole sound (at a gain of one), once whole; until then `None`,
/// and this ask reads [`OUTLINE_STEP`] more of its hops. `None` too where
/// no shell made it yet.
pub fn outline(sound: &Sound) -> Option<[f32; BANDS]> {
    OUTLINES.with_borrow_mut(|o| {
        let (_, kept) = o.iter_mut().find(|(s, _)| s == sound)?;
        if kept.whole {
            return Some(kept.most);
        }
        let samples = kept.samples.clone()?;
        let samples = samples.get();
        let hops = ((samples.len() as f64 / kept.rate) / OUTLINE_HOP).ceil().max(1.0) as usize;
        OUTLINE_TRANSFORM.with_borrow_mut(|t| {
            if t.as_ref().is_none_or(|t| t.rate != kept.rate) {
                *t = Some(Transform::new(kept.rate));
            }
            let t = t.as_mut()?;
            let mut bands = [0.0; BANDS];
            let end = (kept.next + OUTLINE_STEP).min(hops);
            for j in kept.next..end {
                t.bands(samples, (j as f64 * OUTLINE_HOP * kept.rate).round() as isize, &mut bands);
                for k in 0..BANDS {
                    kept.most[k] = kept.most[k].max(bands[k]);
                }
            }
            kept.next = end;
            kept.whole = end == hops;
            Some(())
        })?;
        if kept.whole {
            // Its numbers kept, never the samples (a scene's whole waves).
            kept.samples = None;
        }
        kept.whole.then_some(kept.most)
    })
}

/// `sound`'s outline read whole at once (a picture drawn once, a test).
pub fn outline_now(sound: &Sound) -> Option<[f32; BANDS]> {
    loop {
        if let Some(o) = outline(sound) {
            return Some(o);
        }
        if !OUTLINES.with_borrow(|o| o.iter().any(|(s, _)| s == sound)) {
            return None;
        }
    }
}

/// An outline as a spectrum shows it at `gain` (the level its source is
/// heard at): each band's share of the picture's half height.
pub fn outline_shown(most: &[f32; BANDS], gain: f32) -> [f32; BANDS] {
    let g2 = gain * gain;
    std::array::from_fn(|k| if gain > 0.0 { band_shown(k, most[k] * g2) } else { 0.0 })
}

/// TESTS ONLY: every outline forgotten.
#[cfg(test)]
pub fn forget_outlines() {
    OUTLINES.with_borrow_mut(Vec::clear);
}

/// What a shell answers while it plays a preview.
pub type Listener = Rc<dyn Fn() -> Option<Heard>>;

thread_local! {
    static LISTENER: RefCell<Option<Listener>> = const { RefCell::new(None) };
    static HELD: std::cell::Cell<Option<f64>> = const { std::cell::Cell::new(None) };
}

/// TESTS AND TOOLS ONLY: what is heard held at loop second `at` whatever
/// the clock says (`None`: as the clock says), so that a picture of a
/// playing preview is drawn at a second given (the review's export).
pub fn hold_at(at: Option<f64>) {
    HELD.set(at);
}

/// The shell's listener while it plays a preview (`None`: none plays).
pub fn listen(listener: Option<Listener>) {
    LISTENER.with_borrow_mut(|l| *l = listener);
}

/// What is heard of the preview playing now; `None` where none plays (or
/// it is not heard yet: decoding, the browser refused it).
pub fn heard() -> Option<Heard> {
    let l = LISTENER.with_borrow(Clone::clone)?;
    let mut h = l()?;
    if let Some(at) = HELD.get() {
        h.at = at.rem_euclid(h.waves.length.max(Waves::BIN));
    }
    Some(h)
}

/// A loop's second heard at context time `heard` (the clock's now less the
/// output's latency) for a loop whose second 0 plays at `start` and runs
/// `length`; `None` before it starts.
pub fn loop_second(heard: f64, start: f64, length: f64) -> Option<f64> {
    (heard >= start && length > 0.0).then(|| (heard - start).rem_euclid(length))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// After a stall the loops already over are passed over, the one
    /// playing joined part-way; on time nothing is passed over.
    #[test]
    fn a_stall_passes_over_the_loops_already_over() {
        assert_eq!(first_due(10.0, 0.5, 3, 10.4), 3);
        assert_eq!(first_due(10.0, 0.5, 3, 9.0), 3);
        assert_eq!(first_due(10.0, 0.5, 3, 20.2), 20);
        assert_eq!(first_due(10.0, 0.5, 30, 20.2), 30);
        assert_eq!(first_due(10.0, 0.0, 3, 20.2), 3);
        assert_eq!(joined(12.0, 11.0), (12.0, 0.0));
        let (at, into) = joined(12.0, 12.25);
        assert_eq!(at, 12.25);
        assert!((into - 0.25).abs() < 1e-12);
    }

    #[test]
    fn levels_are_kept_by_bin_and_read_round_the_loop() {
        let mut w = Waves::new(1.0);
        assert_eq!(w.music.len(), 100);
        // 0.1 s of a stereo sound at 1 kHz from 0.5 s, its channels the
        // same: a square of 0.5 from 0.53 s on, silence before.
        let samples: Vec<f32> = (0..100)
            .flat_map(|i| {
                let x = if i >= 30 { if i % 2 == 0 { 0.5 } else { -0.5 } } else { 0.0 };
                [x, x]
            })
            .collect();
        w.add(Track::Music, 0.5, &samples, 2, 1000.0, 1.0);
        assert!((w.level(Track::Music, 0.535, 0.0) - 0.5).abs() < 1e-4);
        assert_eq!(w.level(Track::Music, 0.515, 0.0), 0.0);
        assert_eq!(w.level(Track::Music, 0.7, 0.0), 0.0);
        // Round the loop: 1.535 is 0.535.
        assert!((w.level(Track::Music, 1.535, 0.0) - 0.5).abs() < 1e-4);
        // Smoothed over a bin each way: half of the energy.
        assert!((w.level(Track::Music, 0.525, 0.01) - (0.25f32 / 3.0).sqrt()).abs() < 1e-4);
        // Past the loop's end: cut; a gain of its own.
        w.add(Track::Voice, 0.95, &[1.0; 200], 1, 1000.0, 0.5);
        assert!((w.level(Track::Voice, 0.995, 0.0) - 0.5).abs() < 1e-4);
        assert_eq!(w.level(Track::Voice, 0.0, 0.0), 0.0);
    }

    #[test]
    fn what_is_heard_follows_the_levels() {
        let mut w = Waves::new(2.0);
        w.add(Track::Music, 0.0, &[0.5; 100], 1, 100.0, 1.0);
        w.add(Track::Voice, 0.0, &[1.0; 100], 1, 100.0, 1.0);
        let h = Heard {
            scene: "mix",
            at: 0.5,
            levels: Levels { volume: 0.5, voice: 0.25 },
            waves: Rc::new(w),
        };
        assert!((h.level(Track::Music, 0.1) - 0.25).abs() < 1e-6);
        assert!((h.level(Track::Voice, 0.1) - 0.125).abs() < 1e-6);
        // Muted: nothing.
        let muted = Heard {
            levels: Levels { volume: 0.0, voice: 1.0 },
            ..h
        };
        assert_eq!(muted.level(Track::Music, 0.1), 0.0);
        assert_eq!(shown(0.0), 0.0);
        assert_eq!(shown(1.0), 1.0);
        assert!((shown(0.5) - (1.0 - 6.0206 / 54.0)).abs() < 1e-3);
    }

    #[test]
    fn a_line_waits_for_the_one_before_and_a_part_without_a_sound_is_left_out() {
        let scene = Scene {
            name: "t",
            length: 6.0,
            music: true,
            music_from: 0.0,
            cues: vec![
                Cue { at: 0.5, part: Part::Line },
                Cue { at: 1.0, part: Part::Line },
                Cue { at: 2.0, part: Part::Clap },
                Cue { at: 2.5, part: Part::Mine },
                Cue { at: 3.0, part: Part::Line },
            ],
            voice: None,
            take: None,
        };
        let p = plays(&scene, |part| match part {
            Part::Line => Some(2.0),
            Part::Clap => Some(0.1),
            Part::Mine => None,
        });
        assert_eq!(p, vec![(0.5, Part::Line), (2.0, Part::Clap), (3.0, Part::Line)]);
        // A second of stereo: faded over FADE at each end, whole between.
        let mut s = vec![1.0f32; 2 * 48_000];
        fade_ends(&mut s, 2, 48_000.0);
        assert_eq!((s[0], s[1]), (0.0, 0.0));
        assert_eq!(s[s.len() - 1], 0.0);
        assert!((s[2 * 1920] - 0.5).abs() < 1e-3, "half way into the fade");
        assert_eq!(s[2 * 24_000], 1.0);
    }

    #[test]
    fn the_loop_second_comes_from_the_clock() {
        assert_eq!(loop_second(9.0, 10.0, 8.0), None);
        assert_eq!(loop_second(10.0, 10.0, 8.0), Some(0.0));
        assert_eq!(loop_second(19.5, 10.0, 8.0), Some(1.5));
    }

    /// A loop of `length` seconds at 48 kHz: on the music, a sine of
    /// `hz` at amplitude `a` throughout; on the events, a burst of 2 kHz
    /// for 60 ms from 1.0 s.
    fn tones(length: f64, hz: f64, a: f32) -> Rc<Waves> {
        let rate = 48_000.0;
        let n = (length * rate) as usize;
        let mut w = Waves::new(length);
        let music: Vec<f32> = (0..n)
            .map(|i| a * (std::f64::consts::TAU * hz * i as f64 / rate).sin() as f32)
            .collect();
        w.add(Track::Music, 0.0, &music, 1, rate, 1.0);
        let burst: Vec<f32> = (0..2880)
            .flat_map(|i| {
                let x = 0.5 * (std::f64::consts::TAU * 2000.0 * i as f64 / rate).sin() as f32;
                [x, x]
            })
            .collect();
        w.add(Track::Events, 1.0, &burst, 2, rate, 1.0);
        Rc::new(w)
    }

    fn band_of(hz: f64) -> usize {
        (0..BANDS).find(|&k| (band_edges(k).0..band_edges(k).1).contains(&hz)).unwrap()
    }

    /// The spectrum's cost (a measurement: `cargo test --release -p
    /// ddi-ui --lib spectrum_cost -- --ignored --nocapture`): a frame of
    /// two sources at 60 frames a second, and an eight-second loop's
    /// outline, each ask's share of it and the whole.
    #[test]
    #[ignore = "a measurement"]
    fn spectrum_cost() {
        let waves = tones(8.0, 440.0, 0.5);
        let mut a = Analysis::new();
        let mut now = [0.0; BANDS];
        let frames = 600;
        let t = std::time::Instant::now();
        for f in 0..frames {
            let at = 2.0 + f as f64 / 60.0;
            for track in [Track::Music, Track::Events] {
                a.bands(&heard_at(&waves, at % 8.0, 1.0), track, &mut now);
            }
        }
        let each = t.elapsed() / frames;
        forget_outlines();
        made(&scene_of(8.0), &waves);
        let sound = Sound::Music { from_ms: 0, length_ms: 8000 };
        let (mut asks, mut most) = (0, std::time::Duration::ZERO);
        let t = std::time::Instant::now();
        loop {
            let s = std::time::Instant::now();
            let done = outline(&sound).is_some();
            most = most.max(s.elapsed());
            asks += 1;
            if done {
                break;
            }
        }
        let whole = t.elapsed();
        println!(
            "spectrum: {each:?} a frame (two sources); an 8 s outline whole in {whole:?} over {asks} asks, at most {most:?} an ask"
        );
        forget_outlines();
    }

    /// A scene of `length` seconds with music and a clap at 1 s.
    fn scene_of(length: f64) -> Scene {
        Scene {
            name: "t",
            length,
            music: true,
            music_from: 0.0,
            cues: vec![Cue { at: 1.0, part: Part::Clap }],
            voice: None,
            take: None,
        }
    }

    fn heard_at(waves: &Rc<Waves>, at: f64, volume: f32) -> Heard {
        Heard {
            scene: "t",
            at,
            levels: Levels { volume, voice: 1.0 },
            waves: waves.clone(),
        }
    }

    /// The waves keep each track's samples round the loop, mixed to one
    /// channel at their gain, from where each sound starts.
    #[test]
    fn the_waves_keep_each_tracks_samples() {
        let mut w = Waves::new(1.0);
        w.add(Track::Voice, 0.5, &[1.0, 0.0, 0.5, 0.5], 2, 100.0, 0.5);
        assert_eq!(w.rate, 100.0);
        assert_eq!(w.samples[1].len(), 100);
        assert_eq!(&w.samples[1][49..52], &[0.0, 0.25, 0.25]);
        assert!(w.samples[0].is_empty() && w.samples[2].is_empty());
        // Another rate read at the nearest sample of the waves' own.
        w.add(Track::Voice, 0.9, &[1.0; 50], 1, 50.0, 1.0);
        assert_eq!(w.samples[1][95], 1.0);
        assert_eq!(w.samples[1][99], 1.0, "cut at the loop's end");
    }

    /// A tone's band stands out of its spectrum, as loud as its mean
    /// square says on the picture's scale; another track's sound is not in
    /// it; muted, nothing.
    #[test]
    fn a_tone_shows_in_its_band() {
        let waves = tones(4.0, 440.0, 0.5);
        let mut a = Analysis::new();
        let mut now = [0.0; BANDS];
        a.bands(&heard_at(&waves, 2.5, 1.0), Track::Music, &mut now);
        let k = band_of(440.0);
        let top = (0..BANDS).max_by(|&x, &y| now[x].total_cmp(&now[y])).unwrap();
        assert_eq!(top, k, "{now:?}");
        // A sine's mean square is half its amplitude's square; most of it
        // falls in its band.
        let expect = band_shown(k, 0.125);
        assert!((now[k] - expect).abs() < 0.03, "{} {expect}", now[k]);
        assert!(now[k.saturating_sub(4)] < now[k] - 0.4 && now[k + 4] < now[k] - 0.4, "{now:?}");
        // Half the volume: 6 dB down on a scale of SPECTRUM_DB.
        a.bands(&heard_at(&waves, 2.5, 0.5), Track::Music, &mut now);
        assert!((now[k] - (expect - 6.0206 / SPECTRUM_DB)).abs() < 0.03, "{}", now[k]);
        a.bands(&heard_at(&waves, 2.5, 0.0), Track::Music, &mut now);
        assert_eq!(now, [0.0; BANDS]);
        // The voice has nothing.
        a.bands(&heard_at(&waves, 2.5, 1.0), Track::Voice, &mut now);
        assert_eq!(now, [0.0; BANDS]);
    }

    /// A sound's outline is the loudest each band of it is over the whole
    /// of it, whatever second is heard: a short burst's band stands as
    /// high as the burst at its loudest, the tone's as the tone; read a
    /// share an ask until whole, then kept (the same each time); shown at
    /// a gain as the bands now are, muted nothing.
    #[test]
    fn a_sound_s_outline_is_its_loudest_over_the_whole_of_it() {
        forget_outlines();
        let waves = tones(4.0, 440.0, 0.5);
        made(&scene_of(4.0), &waves);
        let (tone, burst) = (band_of(440.0), band_of(2000.0));
        // The burst's loudest moment, as the spectrum shows it.
        let mut a = Analysis::new();
        let mut now = [0.0; BANDS];
        let loudest = (0..80)
            .map(|j| {
                a.bands(&heard_at(&waves, 0.98 + j as f64 * 0.001, 1.0), Track::Events, &mut now);
                now[burst]
            })
            .fold(0.0, f32::max);
        assert!(loudest > 0.5, "{loudest}");
        let events = Sound::Part(Part::Clap);
        let mut asks = 0;
        let most = loop {
            asks += 1;
            if let Some(m) = outline(&events) {
                break m;
            }
            assert!(asks < 1000);
        };
        assert!(asks > 2, "read in shares: {asks}");
        let shown = outline_shown(&most, 1.0);
        assert!((shown[burst] - loudest).abs() < 0.03, "{} {loudest}", shown[burst]);
        assert!(shown[band_of(200.0)] < shown[burst] - 0.4, "{shown:?}");
        // The music's: the tone's band as the tone now.
        let music = outline_now(&Sound::music_of(&scene_of(4.0))).unwrap();
        a.bands(&heard_at(&waves, 2.5, 1.0), Track::Music, &mut now);
        assert!((outline_shown(&music, 1.0)[tone] - now[tone]).abs() < 0.02);
        // Half the gain: 6 dB down; muted: nothing.
        let (full, half) = (outline_shown(&music, 0.5), outline_shown(&music, 0.25));
        assert!(full[tone] < 1.0, "{full:?}");
        assert!((half[tone] - (full[tone] - 6.0206 / SPECTRUM_DB)).abs() < 0.01);
        assert_eq!(outline_shown(&most, 0.0), [0.0; BANDS]);
        // Kept: the same again, and the same waves made again change
        // nothing.
        made(&scene_of(4.0), &waves);
        assert_eq!(outline(&events), Some(most));
        // A sound nobody made: none.
        assert_eq!(outline_now(&Sound::Line), None);
        forget_outlines();
    }

    /// An outline once whole keeps its numbers, never the samples it was
    /// read from (review 3, settings-sound-motion F4: every scene's waves
    /// kept for the session); a line said differently is still read again.
    #[test]
    fn a_whole_outline_lets_its_samples_go() {
        forget_outlines();
        let waves = tones(4.0, 440.0, 0.5);
        made(&scene_of(4.0), &waves);
        assert!(Rc::strong_count(&waves) > 1, "kept while read");
        let music = outline_now(&Sound::music_of(&scene_of(4.0))).unwrap();
        let clap = outline_now(&Sound::Part(Part::Clap)).unwrap();
        assert_eq!(Rc::strong_count(&waves), 1, "let go once whole");
        // The same again: kept as they were, nothing held.
        made(&scene_of(4.0), &waves);
        assert_eq!(outline(&Sound::music_of(&scene_of(4.0))), Some(music));
        assert_eq!(outline(&Sound::Part(Part::Clap)), Some(clap));
        assert_eq!(Rc::strong_count(&waves), 1);
        // A line: one said, then another, read again; the first again
        // the same as it was.
        let line = |hz: f64| {
            let mut w = Waves::new(4.0);
            let s: Vec<f32> = (0..48_000).map(|i| 0.5 * (std::f64::consts::TAU * hz * i as f64 / 48_000.0).sin() as f32).collect();
            w.add(Track::Voice, 1.0, &s, 1, 48_000.0, 1.0);
            Rc::new(w)
        };
        let voice = Scene { cues: vec![Cue { at: 1.0, part: Part::Line }], music: false, ..scene_of(4.0) };
        let (low, high) = (line(300.0), line(3000.0));
        made(&voice, &low);
        let first = outline_now(&Sound::Line).unwrap();
        made(&voice, &high);
        let second = outline_now(&Sound::Line).unwrap();
        assert_ne!(first, second, "another line read again");
        made(&voice, &high);
        assert_eq!(outline(&Sound::Line), Some(second), "the same line kept");
        assert_eq!((Rc::strong_count(&low), Rc::strong_count(&high)), (1, 1));
        forget_outlines();
    }

    thread_local! {
        /// Samples fingerprinted on this thread ([`print`]).
        pub(super) static PRINTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    }

    /// A sound kept made again is passed over without reading its samples
    /// but a line, read once to know it (efficiency 6, round S5C).
    #[test]
    fn a_sound_kept_is_known_without_reading_it() {
        forget_outlines();
        let waves = tones(4.0, 440.0, 0.5);
        made(&scene_of(4.0), &waves);
        PRINTS.set(0);
        made(&scene_of(4.0), &waves);
        let again = PRINTS.get();
        let mut w = Waves::new(4.0);
        w.add(Track::Voice, 1.0, &vec![0.25f32; 48_000], 1, 48_000.0, 1.0);
        let line = Rc::new(w);
        let voice = Scene {
            cues: vec![Cue {
                at: 1.0,
                part: Part::Line,
            }],
            music: false,
            ..scene_of(4.0)
        };
        made(&voice, &line);
        PRINTS.set(0);
        made(&voice, &line);
        let line_again = PRINTS.get();
        eprintln!(
            "samples read: {again} for the music and the clap again, {line_again} for the line again"
        );
        assert_eq!((again, line_again), (0, 1));
        forget_outlines();
    }

    /// The game's own sound made by a shell: kept once, read whole.
    #[test]
    fn a_part_made_alone_has_its_outline() {
        forget_outlines();
        let burst: Vec<f32> =
            (0..2880).map(|i| 0.5 * (std::f64::consts::TAU * 2000.0 * i as f64 / 48_000.0).sin() as f32).collect();
        made_part(Part::Mine, &burst, 48_000.0);
        let most = outline_now(&Sound::Part(Part::Mine)).unwrap();
        let shown = outline_shown(&most, 1.0);
        let top = (0..BANDS).max_by(|&x, &y| shown[x].total_cmp(&shown[y])).unwrap();
        assert_eq!(top, band_of(2000.0));
        // Made again (another shell's rate): the first kept.
        made_part(Part::Mine, &[0.0; 100], 44_100.0);
        assert_eq!(outline_now(&Sound::Part(Part::Mine)), Some(most));
        forget_outlines();
    }

    /// What is heard held at a second (the review's export): the clock's
    /// second replaced, round the loop.
    #[test]
    fn what_is_heard_may_be_held_at_a_second() {
        let waves = Rc::new(Waves::new(2.0));
        listen(Some(Rc::new(move || Some(heard_at(&waves, 0.25, 1.0)))));
        hold_at(Some(3.5));
        assert_eq!(heard().map(|h| h.at), Some(1.5));
        hold_at(None);
        assert_eq!(heard().map(|h| h.at), Some(0.25));
        listen(None);
    }

    #[test]
    fn a_listener_answers_until_it_is_taken_away() {
        assert!(heard().is_none());
        let waves = Rc::new(Waves::new(1.0));
        listen(Some(Rc::new(move || {
            Some(Heard {
                scene: "mix",
                at: 0.25,
                levels: Levels { volume: 1.0, voice: 1.0 },
                waves: waves.clone(),
            })
        })));
        assert_eq!(heard().map(|h| h.at), Some(0.25));
        listen(None);
        assert!(heard().is_none());
    }
}
