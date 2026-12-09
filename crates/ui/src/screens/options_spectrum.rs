//! The spectrum of what a sound preview plays, as heard now (round PX-D,
//! `docs/plans/ui-levels.md`, section 29): the volumes' dials' picture
//! and the strip under Assist clap's and Mine sound's scenes.
//!
//! - One vertical line a frequency band, low to high from the left
//!   ([`crate::state::sound_preview::BANDS`], a logarithmic scale), each
//!   centered on the middle line and as tall as its band is loud now on a
//!   scale of decibels; two sources' lines interleaved, each in its color
//!   (the music the accent, the voice gold, the game's own sounds white),
//!   so that neither hides the other.
//! - Under them, each source's outline (round PX-F; PX-D's falling peaks
//!   before it): a smooth curve through the loudest each band of that
//!   sound is over the whole of it (the music's loop, the announcer's
//!   line, the clap), read once from its own samples by the same
//!   transform and kept for the session
//!   ([`crate::state::sound_preview::outline`]), at the level the picture
//!   gives the source; drawn whether the sound plays or not, so the lines
//!   play inside a shape that stands still ([`OUTLINE`]).
//! - Live, from the samples the shell handed its mixer at the second it
//!   says is heard (`sound_preview::heard`, its audio clock less the
//!   output's latency); each source at the level it is heard at, so that
//!   muted, or with nothing heard (the browser refused the sound, it is
//!   still decoding), every line rests flat.
//! - Standing still (a card, reduced motion): a still spectrum of the
//!   kind each source has, at the levels ([`still_bands`]); a tile whose
//!   sound is not heard keeps its drawing from frame to frame while what it
//!   is drawn from stays the same ([`Kept`], round DA).

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use ddi_actor::curve::Style;
use ddi_actor::{Actor, GraphFill, Rgba};
use ddi_engine::demo::scene::SceneSound;

use super::Env;
use super::frame;
use super::options_cards_art::{alpha, piece};
use crate::state::sound_preview::{self as preview, Analysis, BANDS, Heard, SPECTRUM_DB, Sound, Track};

thread_local! {
    /// Whether the sounds' outline is drawn (the review's sheets draw the
    /// dial without it too: [`set_outline`]).
    static OUTLINE: Cell<bool> = const { Cell::new(true) };
}

/// TESTS AND TOOLS ONLY: the sounds' outline drawn or not (the review's
/// comparison; drawn by default).
pub fn set_outline(on: bool) {
    OUTLINE.set(on);
}

/// What a source of the spectrum is: its track, its color's name in the
/// look and its parts' names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Music,
    Voice,
    /// The game's own sounds (the clap, the mine sound).
    Events,
}

impl Source {
    fn track(self) -> Track {
        match self {
            Source::Music => Track::Music,
            Source::Voice => Track::Voice,
            Source::Events => Track::Events,
        }
    }

    fn color(self) -> &'static str {
        match self {
            Source::Music => "Accent",
            Source::Voice => "Gold",
            Source::Events => "Text",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Source::Music => "Music",
            Source::Voice => "Voice",
            Source::Events => "Events",
        }
    }
}

/// What a still spectrum is the still of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Still {
    /// Music: loud in the low bands, level across (as music reads on the
    /// tilted scale), with some shape.
    Music,
    /// A voice: its bands from about 200 Hz to 4 kHz.
    Voice,
    /// The assist clap: two bands of noise about 1.1 and 2.4 kHz.
    Clap,
    /// The mine sound: a thump about 50 to 190 Hz and a crackle about
    /// 900 Hz.
    Mine,
    /// Nothing.
    Silent,
}

/// A still spectrum of `kind` heard at `gain` (0 to 1): each band's share
/// of the picture's half height, on the scale the live one uses.
pub fn still_bands(kind: Still, gain: f32) -> [f32; BANDS] {
    let mut out = [0.0; BANDS];
    if gain <= 0.0 || kind == Still::Silent {
        return out;
    }
    let g = 20.0 * gain.log10();
    let bump = |k: f32, at: f32, wide: f32| (-((k - at) / wide).powi(2)).exp();
    for (k, v) in out.iter_mut().enumerate() {
        let x = k as f32;
        // Decibels under a band filling the picture.
        let db = match kind {
            Still::Music => -12.0 - 0.35 * x + 4.0 * (x * 0.9).sin() + 3.0 * (x * 2.3).cos(),
            Still::Voice => -60.0 + 44.0 * bump(x, 12.0, 4.5) + 4.0 * (x * 1.7).sin(),
            Still::Clap => -60.0 + 46.0 * bump(x, 14.0, 1.6).max(0.85 * bump(x, 17.0, 1.6)),
            Still::Mine => -60.0 + 48.0 * bump(x, 6.0, 2.0).max(0.8 * bump(x, 12.0, 1.5)),
            Still::Silent => -SPECTRUM_DB,
        };
        *v = ((db + g + SPECTRUM_DB) / SPECTRUM_DB).clamp(0.0, 1.0);
    }
    out
}

/// A source's bands as drawn: now and, where it is known, its sound's
/// outline at the level drawn.
pub struct Line {
    pub source: Source,
    pub now: [f32; BANDS],
    pub outline: Option<[f32; BANDS]>,
}

impl Line {
    /// `source`'s line, `now`, with `sound`'s outline at `gain` where it
    /// is known (and drawn: [`set_outline`]).
    pub fn of(source: Source, now: [f32; BANDS], sound: Option<&Sound>, gain: f32) -> Line {
        let outline = sound
            .filter(|_| OUTLINE.get())
            .and_then(preview::outline)
            .map(|most| preview::outline_shown(&most, gain));
        Line { source, now, outline }
    }
}

/// `source`'s bands as `heard` now (its spectrum through `analysis`).
pub fn heard_now(analysis: &RefCell<Analysis>, heard: &Heard, source: Source) -> [f32; BANDS] {
    let mut now = [0.0; BANDS];
    analysis.borrow_mut().bands(heard, source.track(), &mut now);
    now
}

/// The spectrum `lines` draw, `[w, h]` around its middle, its lines
/// across `width` of it and up to `half` above and below the middle line.
pub fn draw(env: &Env, name: &str, [_, h]: [f32; 2], width: f32, half: f32, lines: &[Line]) -> Actor {
    let n = lines.len().max(1);
    let slots = BANDS * n;
    let slot = width / slots as f32;
    let lw = (slot * 0.56).max(1.0);
    let x0 = -width / 2.0;
    let mut c = vec![piece("Middle", [width + lw, 1.0], [0.0, 0.0], alpha(env.color("Muted"), 0.5), 0.0)];
    for (s, line) in lines.iter().enumerate() {
        let color = env.color(line.source.color());
        let label = line.source.name();
        let x = |k: usize| x0 + ((k * n + s) as f32 + 0.5) * slot;
        // The outline first, under the lines: a soft body between its
        // two edges and a stroke along each, where it rises off the
        // middle line.
        if let Some(most) = &line.outline {
            c.extend(outline(label, most, Place { h, half, x0, slot, n, s }, color));
        }
        for (k, &now) in line.now.iter().enumerate() {
            let tall = (2.0 * now * half).max(lw);
            let a = if now > 0.0 { 1.0 } else { 0.45 };
            c.push(piece(&format!("{label}{k}"), [lw, tall], [x(k), 0.0], alpha(color, a), lw / 2.0));
        }
    }
    frame(name, c)
}

/// Where a spectrum's outline is drawn: the spectrum's height and its
/// lines' half height, its first slot's left and a slot's width, its
/// lines and this line's place among them.
#[derive(Clone, Copy)]
struct Place {
    h: f32,
    half: f32,
    x0: f32,
    slot: f32,
    n: usize,
    s: usize,
}

thread_local! {
    /// The outlines' curves drawn, by everything they are drawn from: an
    /// outline is its sound's, read once a session, at the level shown,
    /// so the frames of a picture draw the same ones (at most
    /// [`OUTLINES_KEPT`], all forgotten past it).
    static OUTLINES: RefCell<HashMap<OutlineKey, Vec<Actor>>> = RefCell::default();
    /// TESTS ONLY: the outlines made and those taken as made before.
    #[cfg(test)]
    static OUTLINES_COUNTED: Cell<(usize, usize)> = const { Cell::new((0, 0)) };
    /// TESTS ONLY: the strips' and voices' spectrums built.
    #[cfg(test)]
    static BUILT: Cell<usize> = const { Cell::new(0) };
}

/// What an outline is drawn from: its source's name and the bits of its
/// values, its place and its color ([`OUTLINES`]).
type OutlineKey = (&'static str, Vec<u32>);

/// The most outlines kept ([`OUTLINES`]).
const OUTLINES_KEPT: usize = 256;

/// The curves of `label`'s outline `most` drawn at `at` in `color`: as
/// made before for the same, else made.
fn outline(label: &'static str, most: &[f32; BANDS], at: Place, color: Rgba) -> Vec<Actor> {
    let Place { h, half, x0, slot, n, s } = at;
    let key: Vec<u32> = most
        .iter()
        .chain(&[h, half, x0, slot, n as f32, s as f32])
        .chain(&color)
        .map(|v| v.to_bits())
        .collect();
    let key = (label, key);
    if let Some(made) = OUTLINES.with_borrow(|o| o.get(&key).cloned()) {
        #[cfg(test)]
        OUTLINES_COUNTED.set((OUTLINES_COUNTED.get().0, OUTLINES_COUNTED.get().1 + 1));
        return made;
    }
    #[cfg(test)]
    OUTLINES_COUNTED.set((OUTLINES_COUNTED.get().0 + 1, OUTLINES_COUNTED.get().1));
    let made = outline_made(label, most, at, color);
    OUTLINES.with_borrow_mut(|o| {
        if o.len() >= OUTLINES_KEPT {
            o.clear();
        }
        o.insert(key, made.clone());
    });
    made
}

/// [`outline`]'s curves made.
fn outline_made(label: &str, most: &[f32; BANDS], Place { h, half, x0, slot, n, s }: Place, color: Rgba) -> Vec<Actor> {
    let mut c = Vec::new();
    // A band's place, one beyond either end too (where a run of peaks at
    // an end comes down to the middle line).
    let xf = |k: f32| x0 + (k * n as f32 + s as f32 + 0.5) * slot;
    let v: Vec<f32> = most.iter().map(|p| p.max(0.0) * half).collect();
    let mut k = 0;
    let mut run = 0;
    while k < BANDS {
        if v[k] <= 0.75 {
            k += 1;
            continue;
        }
        let start = k;
        while k < BANDS && v[k] > 0.75 {
            k += 1;
        }
        // From the band below the run to the one above it, each at the
        // middle line where the run meets an end.
        let mut part: Vec<f32> = Vec::with_capacity(k - start + 2);
        part.push(if start == 0 { 0.0 } else { v[start - 1] });
        part.extend_from_slice(&v[start..k]);
        part.push(if k == BANDS { 0.0 } else { v[k] });
        let span = [xf(start as f32 - 1.0), xf(k as f32)];
        let part = &part[..];
        let fill = Style {
            stroke: 0.0,
            fill: GraphFill::Mirrored,
            base: 0.0,
        };
        c.push(crate::look::curve(&format!("{label}OutlineFill{run}"), part, span, fill, alpha(color, 0.14)));
        let stroke = Style {
            stroke: (h * 0.006).max(1.0),
            fill: GraphFill::None,
            base: 0.0,
        };
        let up: Vec<f32> = part.iter().map(|y| -y).collect();
        c.push(crate::look::curve(&format!("{label}OutlineTop{run}"), &up, span, stroke, alpha(color, 0.8)));
        c.push(crate::look::curve(&format!("{label}OutlineBottom{run}"), part, span, stroke, alpha(color, 0.8)));
        run += 1;
    }
    c
}

/// The tallest line of `lines` now (a test's reading of a picture).
pub fn tallest(lines: &[Line], source: Source) -> f32 {
    lines
        .iter()
        .filter(|l| l.source == source)
        .flat_map(|l| l.now)
        .fold(0.0, f32::max)
}

/// A spectrum's state kept across a picture's frames: its analysis.
pub type Shared = Rc<RefCell<Analysis>>;

/// A fresh analysis for a picture.
pub fn shared() -> Shared {
    Rc::new(RefCell::new(Analysis::new()))
}

/// The strip's share of its tile's picture's height.
pub const STRIP: f32 = 0.2;

/// A picture's spectrum while its sound is not heard (round DA): drawn
/// once and kept, drawn again only when what it is drawn from changes
/// ([`Kept::key`]); a tile not heard built it every frame before.
#[derive(Default)]
struct Kept(RefCell<Option<(Vec<u32>, Actor)>>);

impl Kept {
    /// What a spectrum not heard is drawn from, and nothing else (the
    /// test `a_strip_not_heard_is_drawn_from_its_key_alone`): its size, the
    /// look's colors it is drawn in, and its lines (each one's bands as
    /// still, from its sound, its side and the volume, and its sound's
    /// outline as known now and drawn or not, [`Line::of`]).
    fn key(env: &Env, size: [f32; 2], lines: &[Line]) -> Vec<u32> {
        let colors = ["Muted", "Plate2", "Line2", "Accent", "Gold", "Text"].map(|c| env.color(c));
        let mut key: Vec<f32> = size.to_vec();
        key.extend(colors.iter().flatten());
        for l in lines {
            key.push(l.source as u8 as f32);
            key.extend(l.now);
            match &l.outline {
                Some(o) => key.extend(o),
                None => key.push(-1.0),
            }
        }
        key.into_iter().map(f32::to_bits).collect()
    }

    /// The drawing kept for `key`, else `draw`'s, kept.
    fn or_draw(&self, key: Vec<u32>, draw: impl FnOnce() -> Actor) -> Actor {
        let mut kept = self.0.borrow_mut();
        if let Some((k, a)) = kept.as_ref()
            && *k == key
        {
            return a.clone();
        }
        let a = draw();
        *kept = Some((key, a.clone()));
        a
    }

    /// Heard: nothing kept (the next frame not heard draws again).
    fn forget(&self) {
        self.0.borrow_mut().take();
    }
}

/// The strip under row `id`'s scene (Assist clap, Mine sound) on side
/// `on` (round PX-D): the spectrum of the music and of the row's sound,
/// live while the tile's own sound is heard (its scene's name,
/// `super::options_sounds::scene_name`); else a still of them at the
/// game's `volume` (the card, a tile not focused, nothing heard yet), the
/// row's sound there only on its On side. Under them each sound's outline
/// (round PX-F), the music's always and the row's sound's on its On side
/// alone, whether it sounds or not.
pub fn strip(id: &str, on: bool, volume: f32) -> super::chooser::DrawFn {
    let value = usize::from(on);
    let name = super::options_sounds::scene_name(id, value);
    let sound = super::options_sounds::sound_of(id).unwrap_or(SceneSound::Clap);
    let (kind, part) = match (on, sound) {
        (false, _) => (Still::Silent, None),
        (true, SceneSound::Mine) => (Still::Mine, Some(preview::Part::Mine)),
        (true, SceneSound::Clap) => (Still::Clap, Some(preview::Part::Clap)),
    };
    let music = super::options_sounds::tile_scene(id, value).map(|s| Sound::music_of(&s));
    let event = part.map(Sound::Part);
    let analysis = shared();
    let still = (still_bands(Still::Music, volume), still_bands(kind, volume));
    let kept = Kept::default();
    Rc::new(move |env, [w, h], _| {
        let heard = preview::heard().filter(|h| h.scene == name);
        let (music_now, event_now) = match &heard {
            Some(h) => (heard_now(&analysis, h, Source::Music), heard_now(&analysis, h, Source::Events)),
            None => still,
        };
        let lines = [
            Line::of(Source::Music, music_now, music.as_ref(), volume),
            Line::of(Source::Events, event_now, event.as_ref(), volume),
        ];
        let build = || {
            #[cfg(test)]
            BUILT.set(BUILT.get() + 1);
            // Along the picture's bottom, its whole width, opaque: the
            // field ends at it (its notes come up from behind its edge).
            let sh = h * STRIP;
            let y = h / 2.0 - sh / 2.0;
            let mut plate = piece("StripPlate", [w, sh], [0.0, 0.0], env.color("Plate2"), 0.0);
            plate.decoration = true;
            let mut edge = piece("StripEdge", [w, 1.0], [0.0, -sh / 2.0], alpha(env.color("Line2"), 0.9), 0.0);
            edge.decoration = true;
            let spectrum = draw(env, "Spectrum", [w, sh], w - 20.0, sh * 0.42, &lines);
            let mut f = frame("Strip", vec![plate, edge, spectrum]);
            crate::look::call(&mut f, "y", &[y]);
            frame("StripOver", vec![f])
        };
        if heard.is_some() {
            kept.forget();
            return build();
        }
        kept.or_draw(Kept::key(env, [w, h], &lines), build)
    })
}

/// An announcer's parameter's tile's picture (round LR, section 42): the
/// spectrum of its scene ([`super::options_sounds::param_scene`], named
/// `scene`), the music's and the voice's lines interleaved as the volumes'
/// dials draw them, live while that scene is heard (the line said under
/// the tile's value); else a still of a voice over the music at the
/// game's `volume` and the voice's `share` of it. The music's outline
/// always, the voice's only while its own line is heard (another tile's
/// line is another line). Not `live` (the card), always the still.
pub fn voice(scene: &'static str, volume: f32, share: f32, live: bool) -> super::chooser::MovingFn {
    let music = Sound::music_of(&preview::mix());
    let analysis = shared();
    let still = (still_bands(Still::Music, volume), still_bands(Still::Voice, volume * share));
    let kept = Kept::default();
    Rc::new(move |env, [w, h], _, _| {
        let heard = preview::heard().filter(|h| live && h.scene == scene);
        let (music_now, voice_now) = match &heard {
            Some(h) => (heard_now(&analysis, h, Source::Music), heard_now(&analysis, h, Source::Voice)),
            None => still,
        };
        let line = heard.as_ref().map(|_| Sound::Line);
        let lines = [
            Line::of(Source::Music, music_now, Some(&music), volume),
            Line::of(Source::Voice, voice_now, line.as_ref(), volume * share),
        ];
        let build = || {
            #[cfg(test)]
            BUILT.set(BUILT.get() + 1);
            let mut f = draw(env, "Spectrum", [w, h], w - 24.0, h * 0.42, &lines);
            f.name = "VoiceSpectrum".into();
            f
        };
        if heard.is_some() {
            kept.forget();
            return build();
        }
        kept.or_draw(Kept::key(env, [w, h], &lines), build)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A still spectrum follows its gain on the live one's scale: muted,
    /// flat; each kind loud where it should be.
    #[test]
    fn a_still_spectrum_follows_its_gain() {
        assert_eq!(still_bands(Still::Music, 0.0), [0.0; BANDS]);
        assert_eq!(still_bands(Still::Silent, 1.0), [0.0; BANDS]);
        let full = still_bands(Still::Music, 1.0);
        let half = still_bands(Still::Music, 0.5);
        for k in 0..BANDS {
            assert!(full[k] >= half[k], "{k}");
        }
        let at = |b: [f32; BANDS]| (0..BANDS).max_by(|&a, &c| b[a].total_cmp(&b[c])).unwrap();
        assert!((13..=17).contains(&at(still_bands(Still::Clap, 1.0))));
        assert!((4..=8).contains(&at(still_bands(Still::Mine, 1.0))));
        assert!((9..=15).contains(&at(still_bands(Still::Voice, 1.0))));
    }

    /// An outline is made once for its sound and level, then drawn from
    /// what was made: each frame of a picture made it again before.
    #[test]
    fn an_outline_is_made_once_for_its_sound_and_level() {
        let env = super::super::test_kit::env();
        let most: [f32; BANDS] = std::array::from_fn(|k| if k % 5 < 3 { 0.6 } else { 0.0 });
        let line = |gain: f32| Line {
            source: Source::Music,
            now: [0.2; BANDS],
            outline: Some(most.map(|v| v * gain)),
        };
        let draw_at = |gain| draw(&env, "Spectrum", [400.0, 80.0], 380.0, 30.0, &[line(gain)]);
        OUTLINES.with_borrow_mut(HashMap::clear);
        OUTLINES_COUNTED.set((0, 0));
        let frames: Vec<Actor> = (0..10).map(|_| draw_at(1.0)).collect();
        let other = draw_at(0.5);
        // Ten frames at one level, one at another: two made, nine taken
        // as made (before, all eleven were made).
        assert_eq!(OUTLINES_COUNTED.get(), (2, 9));
        assert!(frames.windows(2).all(|w| w[0] == w[1]));
        assert_ne!(frames[0], other);
    }

    fn cx() -> crate::screen::Cx {
        crate::screen::Cx::new(
            false,
            ddi_actor::screen::Viewport::new([1280.0, 720.0], [1280.0, 720.0], 1.0),
            0.0,
            0.0,
            None,
            Rc::default(),
        )
    }

    /// What is heard: `scene` at loop second `at` and `volume`.
    fn heard_as(scene: &'static str, at: f64, volume: f32) {
        let waves = Rc::new(preview::Waves::new(4.0));
        preview::listen(Some(Rc::new(move || {
            Some(Heard {
                scene,
                at,
                levels: preview::Levels { volume, voice: 1.0 },
                waves: waves.clone(),
            })
        })));
    }

    /// Assist clap's On strip at `volume`, `size`, drawn once by a strip
    /// of its own (no drawing kept from a frame before).
    fn strip_once(volume: f32, size: [f32; 2]) -> String {
        let env = super::super::test_kit::env();
        let draw = strip("assist_clap", true, volume);
        format!("{:?}", draw(&env, size, &mut cx()))
    }

    /// Round DA, item 26, pinned before a tile not heard kept its drawing:
    /// a strip not heard is drawn from nothing but its sound and side and
    /// the volume (the strip's own), its size, the look's colors, whether
    /// outlines are drawn and each sound's outline as known now. Neither
    /// the clock nor another tile's sound heard, at any second or level,
    /// changes it (no motion of its own: reduced motion changes nothing
    /// either); its sound's outline coming in does, as do the size and the
    /// outlines drawn or not. An announcer's parameter's tile likewise.
    #[test]
    fn a_strip_not_heard_is_drawn_from_its_key_alone() {
        preview::forget_outlines();
        preview::listen(None);
        let size = [300.0, 220.0];
        let quiet = strip_once(0.8, size);
        for (at, volume) in [(0.0, 1.0), (1.7, 0.3), (3.9, 0.0)] {
            heard_as("mine_sound.on", at, volume);
            assert_eq!(strip_once(0.8, size), quiet, "another tile heard at {at} s, {volume}");
            // Its own scene heard: live, another drawing.
            heard_as("assist_clap.on", at, 1.0);
            assert_ne!(strip_once(0.8, size), quiet, "heard at {at} s");
        }
        preview::listen(None);
        assert_ne!(strip_once(0.8, [300.0, 200.0]), quiet, "the size");
        assert_ne!(strip_once(0.4, size), quiet, "the volume");
        // The clap made: its outline known from now on, unless outlines
        // are not drawn.
        let clap: Vec<f32> = (0..2_000).map(|i| ((i as f32) * 0.31).sin() * (-(i as f32) / 400.0).exp()).collect();
        preview::made_part(preview::Part::Clap, &clap, 48_000.0);
        assert_ne!(strip_once(0.8, size), quiet, "its sound's outline");
        set_outline(false);
        assert_eq!(strip_once(0.8, size), quiet, "the outlines not drawn");
        set_outline(true);
        preview::forget_outlines();
        // An announcer's parameter's tile the same: another tile's line
        // heard, or its own on the card (not live), changes nothing.
        let voice_once = |live: bool| {
            let env = super::super::test_kit::env();
            format!("{:?}", voice("announcer.param.1", 0.8, 0.6, live)(&env, [300.0, 160.0], 0.0, &mut cx()))
        };
        preview::listen(None);
        let quiet = voice_once(true);
        heard_as("announcer.param.2", 1.2, 1.0);
        assert_eq!(voice_once(true), quiet, "another tile's line heard");
        heard_as("announcer.param.1", 1.2, 1.0);
        assert_eq!(voice_once(false), quiet, "the card, its own line heard");
        assert_ne!(voice_once(true), quiet, "its own line heard");
        preview::listen(None);
    }

    /// Round DA, item 26: a tile not heard draws its strip once and keeps
    /// it while nothing it is drawn from changes (each frame built it again
    /// before); the tile heard builds it every frame, and a change of its
    /// key (its size) builds it again.
    #[test]
    fn a_strip_not_heard_is_built_once() {
        preview::forget_outlines();
        preview::listen(None);
        let env = super::super::test_kit::env();
        let draw = strip("assist_clap", true, 0.8);
        let mut cx = cx();
        BUILT.set(0);
        let first = draw(&env, [300.0, 220.0], &mut cx);
        for k in 0..9 {
            heard_as("mine_sound.on", f64::from(k) * 0.4, 1.0);
            assert_eq!(draw(&env, [300.0, 220.0], &mut cx), first);
        }
        assert_eq!(BUILT.get(), 1, "built once in ten frames");
        draw(&env, [320.0, 220.0], &mut cx);
        assert_eq!(BUILT.get(), 2, "a new size: built again");
        heard_as("assist_clap.on", 1.0, 1.0);
        for _ in 0..3 {
            draw(&env, [320.0, 220.0], &mut cx);
        }
        assert_eq!(BUILT.get(), 5, "heard: built every frame");
        preview::listen(None);
        // An announcer's parameter's tile not heard, the same.
        let voice = voice("announcer.param.0", 0.8, 0.6, true);
        BUILT.set(0);
        for t in [0.0, 0.5, 1.0] {
            voice(&env, [300.0, 160.0], t, &mut cx);
        }
        assert_eq!(BUILT.get(), 1, "a voice tile not heard: built once");
    }
}
