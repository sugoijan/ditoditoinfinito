//! Settings' dials (round ST4, `docs/plans/ui-levels.md`, section 24):
//! which rows' values are numbers set by a dial ([`is_dial`]) and, for
//! each, its picture, its stops, its steps and its sentence ([`spec`]).
//!
//! - **Speed**: the field alone, a stream of notes in the player's skin
//!   moving at the speed shown (live, at the field's demo tempo, 150 beats
//!   a minute), and how long an arrow is on screen at that speed with the
//!   player's other settings ([`ddi_engine::battle::reading_horizon`]).
//! - **Volume**, **Announcer volume**: the waveform of what plays (round
//!   PX-B): the shell plays the music with the announcer over it at the
//!   level shown (`options_shell`, `crate::state::sound_preview`), and the
//!   picture draws what is heard of it, the voice over the music, in
//!   curves ([`waves`]).
//! - **Sudden+ and Hidden+ heights**: the field, notes travelling under
//!   the cover at the height shown.
//! - **Hand frame width and height**: the screen, the field and the hand's
//!   frame at the share shown.
//! - **Cursor size**: the pointer drawn at the size shown.
//! - **Chat opacity**: the chat behind the lanes at the opacity shown.
//! - **Start countdown**: the Start button filling as the countdown does.
//! - **A room's Stages, its list's size, Shocks per attack, Attacks at
//!   once**: as many stages, songs, shocks or attacks as the number says.
//! - **The offsets**: no picture (what they move is a few milliseconds),
//!   the number and a sentence of what it means.

use std::rc::Rc;

use ddi_actor::Actor;
use ddi_l10n::msg::options as m;

use super::Env;
use super::chooser::{MovingFn, StillPicture};
use super::dial::{DialPicture, DialSpec, Hear};
use super::frame;
use super::options_cards_art::{alpha, bar, piece, ring};
use super::options_model::{OptionsModel, Sample};
use crate::look::call;
use crate::state::settings::Settings;

/// What a dial's spec is made from: its row's model, id, key
/// ([`super::options_room::rule_key`]) and values, and the settings each
/// value gives, made only for the values shown.
struct Made<'a> {
    model: &'a OptionsModel,
    id: &'a str,
    key: &'a str,
    values: &'a [String],
    at: Rc<dyn Fn(usize) -> Settings>,
}

/// A dial's stops, step, picture, sentence and what it plays, over the
/// spec's defaults.
type Shape = fn(&mut DialSpec, &Made);

/// The rows set by a dial, by key (a key ending in `.` every row whose
/// id starts so), and their shape.
const DIALS: &[(&str, Shape)] = &[
    ("speed", speed_dial),
    ("volume", volume_dial),
    ("announcer_volume", volume_dial),
    ("cover_sudden", cover_dial),
    ("cover_hidden", cover_dial),
    ("hand_frame_width", hand_frame_dial),
    ("hand_frame_height", hand_frame_dial),
    ("cursor_size", cursor_dial),
    ("audio_offset", offset_dial),
    ("visual_offset", offset_dial),
    ("chat_opacity", chat_dial),
    ("start_countdown", countdown_dial),
    ("rule.stages", stages_dial),
    ("rule.list_size", list_size_dial),
    ("rule.shocks", shocks_dial),
    ("rule.at_once", at_once_dial),
    ("profile.audio.", offset_dial),
    ("profile.display.", offset_dial),
];

/// Row `id`'s dial's shape, where a dial sets it.
fn shape_of(id: &str) -> Option<Shape> {
    let key = super::options_room::rule_key(id);
    DIALS
        .iter()
        .find(|(k, _)| *k == key || (k.ends_with('.') && id.starts_with(k)))
        .map(|&(_, shape)| shape)
}

/// Whether row `id`'s value is a number set by a dial.
pub fn is_dial(id: &str) -> bool {
    shape_of(id).is_some()
}

/// Every index of `n` values whose name `keep` takes.
fn stops_where(values: &[String], keep: impl Fn(usize, &str) -> bool) -> Vec<usize> {
    values
        .iter()
        .enumerate()
        .filter(|(i, v)| keep(*i, v))
        .map(|(i, _)| i)
        .collect()
}

/// Row `id`'s dial on `model`'s settings; `None` where it is not one, or
/// has no values.
pub fn spec(model: &OptionsModel, id: &str) -> Option<DialSpec> {
    if !is_dial(id) {
        return None;
    }
    let rows: Vec<super::data::OptionDef> = model.rows_by_id(&[id]).collect();
    spec_in(model, id, &rows)
}

/// [`spec`] from `rows` (the rows Settings shows now: nothing made again).
fn spec_in(model: &OptionsModel, id: &str, rows: &[super::data::OptionDef]) -> Option<DialSpec> {
    let shape = shape_of(id)?;
    let row = rows.iter().find(|r| r.is_home(id))?;
    let values: Vec<String> = row.values().to_vec();
    if values.len() < 2 {
        return None;
    }
    let all: Vec<usize> = (0..values.len()).collect();
    let mut spec = DialSpec {
        id: id.to_string(),
        title: row.label.clone(),
        lead: row.description.clone(),
        values: values.clone(),
        chosen: row.index,
        stops: all.clone(),
        coarse: 1,
        picture: DialPicture::None,
        size: [400.0, 300.0],
        live: false,
        sentence: None,
        detail: None,
        hear: Hear::Nothing,
    };
    // The settings each value gives, made only for the values shown.
    let settings_at = {
        let at = model.previewer();
        let id = id.to_string();
        Rc::new(move |i: usize| at(&id, i))
    };
    let made = Made {
        model,
        id,
        key: &super::options_room::rule_key(id),
        values: &values,
        at: settings_at,
    };
    (shape)(&mut spec, &made);
    Some(spec)
}

/// Speed: a stop at each whole speed, the field as it scrolls.
fn speed_dial(spec: &mut DialSpec, made: &Made) {
    // A stop at each whole speed.
    spec.stops = stops_where(made.values, |_, v| {
        let s: f64 = v
            .trim_start_matches(|c: char| !c.is_ascii_digit())
            .parse()
            .unwrap_or(0.5);
        (s - s.round()).abs() < 1e-6
    });
    spec.coarse = 2;
    spec.size = SPEED_PICTURE;
    spec.live = true;
    let s = made.at.clone();
    spec.picture = DialPicture::Still(Rc::new(move |i| speed_still(&s(i))));
    let s = made.at.clone();
    spec.sentence = Some(Rc::new(move |i| {
        let seconds = on_screen(&s(i));
        String::from(m::dial_speed((seconds * 10.0).round() / 10.0))
    }));
}

/// The volumes (round PX-B): the music with the announcer over it heard
/// at the level shown, the picture its waveform as heard, the voice over
/// the music ([`waves`]); the decibels under the number.
fn volume_dial(spec: &mut DialSpec, made: &Made) {
    spec.stops = vec![0, 25, 50, 75, 100];
    spec.coarse = 5;
    spec.size = [420.0, 300.0];
    // It moves while the preview plays (and rests where none is heard).
    spec.live = true;
    let s = made.at.clone();
    spec.picture = DialPicture::Drawn(Rc::new(move |i| {
        let v = s(i);
        let levels = crate::state::sound_preview::Levels {
            volume: v.volume,
            voice: v.announcer_volume,
        };
        moving(move |env, size, seconds, _| waves(env, size, levels, seconds))
    }));
    let volume = made.key == "volume";
    spec.hear = if volume { Hear::Volume } else { Hear::AnnouncerVolume };
    let s = made.at.clone();
    spec.detail = Some(Rc::new(move |i| {
        let v = s(i);
        let gain = if volume { v.volume } else { v.announcer_volume };
        if gain > 0.0 {
            String::from(m::db((20.0 * gain.log10()).round()))
        } else {
            String::from(m::muted())
        }
    }));
    // Where the preview can play: desktop's player, the web's sample song.
    let heard = made.model.world.sample != Sample::None
        || made.model.world.platform == super::data::Platform::Desktop;
    spec.sentence = Some(if volume {
        // Where no preview can play, no line: the description
        // over the dial says what the volume is already.
        Rc::new(move |i| match (i, heard) {
            (0, _) => String::from(m::dial_volume_silent()),
            (_, true) => String::from(m::dial_volume_heard()),
            _ => String::new(),
        })
    } else {
        Rc::new(|i| {
            String::from(if i == 0 {
                m::dial_announcer_silent()
            } else {
                m::dial_announcer()
            })
        })
    });
}

/// The lane covers: the field under them.
fn cover_dial(spec: &mut DialSpec, made: &Made) {
    spec.stops = vec![0, 25, 50, 75, 100];
    spec.coarse = 5;
    spec.size = COVER_PICTURE;
    spec.live = true;
    let sudden = made.key == "cover_sudden";
    let s = made.at.clone();
    spec.picture = DialPicture::Still(Rc::new(move |i| cover_still(&s(i), sudden)));
}

/// The dancing hand's frame: its place on the screen.
fn hand_frame_dial(spec: &mut DialSpec, made: &Made) {
    spec.size = [480.0, 300.0];
    let s = made.at.clone();
    spec.picture = DialPicture::Drawn(Rc::new(move |i| {
        let v = s(i);
        let (fw, fh) = (v.hand_frame_width, v.hand_frame_height);
        moving(move |env, size, _, cx| hand_frame(env, size, fw, fh, cx))
    }));
}

/// The cursor's size: the cursor as large.
fn cursor_dial(spec: &mut DialSpec, made: &Made) {
    spec.stops = stops_where(made.values, |i, _| i % 16 == 0);
    spec.coarse = 4;
    spec.size = [320.0, 260.0];
    let s = made.at.clone();
    spec.picture = DialPicture::Drawn(Rc::new(move |i| {
        let v = s(i);
        let (style, px) = (v.cursor_style, v.cursor_size);
        moving(move |env, size, _, cx| {
            super::options_choosers::draw_cursor_at(env, style, px, size, 0.0, false, cx)
        })
    }));
}

/// The chat's opacity: the chat behind the lanes.
fn chat_dial(spec: &mut DialSpec, made: &Made) {
    spec.size = [420.0, 300.0];
    let s = made.at.clone();
    spec.picture = DialPicture::Drawn(Rc::new(move |i| {
        let opacity = f32::from(s(i).chat_opacity) / 100.0;
        moving(move |env, size, _, _| chat(env, size, opacity))
    }));
}

/// Start countdown: the countdown, moving.
fn countdown_dial(spec: &mut DialSpec, made: &Made) {
    spec.size = [420.0, 220.0];
    spec.live = true;
    let s = made.at.clone();
    spec.picture = DialPicture::Drawn(Rc::new(move |i| {
        let seconds = s(i).start_countdown;
        moving(move |env, size, t, _| countdown(env, size, seconds, t))
    }));
    let s = made.at.clone();
    spec.sentence = Some(Rc::new(move |i| {
        let seconds = s(i).start_countdown;
        String::from(if seconds <= 0.0 {
            m::dial_countdown_off()
        } else {
            m::dial_countdown(seconds)
        })
    }));
}

/// A room's Stages: the stages, or Open.
fn stages_dial(spec: &mut DialSpec, _: &Made) {
    spec.size = [460.0, 220.0];
    spec.picture = DialPicture::Drawn(Rc::new(|i| {
        moving(move |env, size, _, _| stages(env, size, i))
    }));
    spec.sentence = Some(Rc::new(|i| {
        String::from(if i == 0 {
            m::dial_stages_open()
        } else {
            m::dial_stages(i as f64)
        })
    }));
}

/// A room's list size: so many songs.
fn list_size_dial(spec: &mut DialSpec, _: &Made) {
    spec.size = [420.0, 300.0];
    let sizes = super::options_room::LIST_SIZES;
    spec.picture = DialPicture::Drawn(Rc::new(move |i| {
        let n = sizes.get(i).copied().unwrap_or(0) as usize;
        moving(move |env, size, _, _| songs(env, size, n))
    }));
    spec.sentence = Some(Rc::new(move |i| {
        String::from(m::dial_list_size(sizes.get(i).copied().unwrap_or(0) as f64))
    }));
}

/// Shocks per attack: so many shocks.
fn shocks_dial(spec: &mut DialSpec, made: &Made) {
    spec.size = [320.0, 320.0];
    let counts: Vec<usize> = made.values.iter().map(|v| v.trim().parse().unwrap_or(0)).collect();
    let c = counts.clone();
    spec.picture = DialPicture::Drawn(Rc::new(move |i| {
        let n = c.get(i).copied().unwrap_or(0);
        moving(move |env, size, _, _| shocks(env, size, n))
    }));
    spec.sentence = Some(Rc::new(move |i| {
        String::from(m::dial_shocks(counts.get(i).copied().unwrap_or(0) as f64))
    }));
}

/// Attacks at once: so many, or no limit.
fn at_once_dial(spec: &mut DialSpec, made: &Made) {
    spec.size = [420.0, 260.0];
    // 1, 2, 3, then No limit.
    let counts: Vec<Option<usize>> = made.values.iter().map(|v| v.trim().parse().ok()).collect();
    let c = counts.clone();
    spec.picture = DialPicture::Drawn(Rc::new(move |i| {
        let n = c.get(i).copied().flatten();
        moving(move |env, size, _, _| at_once(env, size, n))
    }));
    spec.sentence = Some(Rc::new(move |i| {
        String::from(match counts.get(i).copied().flatten() {
            Some(n) => m::dial_at_once(n as f64),
            None => m::dial_at_once_any(),
        })
    }));
}

/// The offsets: a millisecond a value, -500 to +500; stops at -250,
/// -100, 0, +100 and +250.
fn offset_dial(spec: &mut DialSpec, made: &Made) {
    // The offsets: a millisecond a value, -500 to +500; stops at
    // -250, -100, 0, +100 and +250.
    spec.stops = vec![250, 400, 500, 600, 750]
        .into_iter()
        .filter(|&i| i < made.values.len())
        .collect();
    spec.coarse = 10;
    let audio = made.id == "audio_offset" || made.id.starts_with("profile.audio.");
    spec.sentence = Some(Rc::new(move |i| {
        let ms = i as f64 - 500.0;
        let n = ms.abs();
        String::from(match (audio, ms.partial_cmp(&0.0)) {
            (true, Some(std::cmp::Ordering::Greater)) => m::dial_audio_later(n),
            (true, Some(std::cmp::Ordering::Less)) => m::dial_audio_earlier(n),
            (true, _) => m::dial_audio_none(),
            (false, Some(std::cmp::Ordering::Greater)) => m::dial_visual_ahead(n),
            (false, Some(std::cmp::Ordering::Less)) => m::dial_visual_behind(n),
            (false, _) => m::dial_visual_none(),
        })
    }));
}

/// A drawing that may move, its lifetimes as [`MovingFn`]'s.
fn moving(f: impl Fn(&Env, [f32; 2], f64, &mut crate::screen::Cx) -> Actor + 'static) -> MovingFn {
    Rc::new(f)
}

/// What row `id`'s card shows of its current value: its dial's picture
/// (a still's request, or a drawing standing still) at its natural size;
/// `None` where its dial has none.
pub fn current(
    model: &OptionsModel,
    id: &str,
    rows: &[super::data::OptionDef],
) -> Option<(DialPicture, usize, [f32; 2])> {
    let spec = spec_in(model, id, rows)?;
    match spec.picture {
        DialPicture::None => None,
        picture => Some((picture, spec.chosen, spec.size)),
    }
}

/// A Speed picture's natural size: tall, so the notes travel far enough
/// for their speed to read.
const SPEED_PICTURE: [f32; 2] = [300.0, 440.0];
/// A cover height's.
const COVER_PICTURE: [f32; 2] = [260.0, 440.0];

/// How long an arrow is on screen before it is hit at `s`'s speed, with
/// its scroll action and its Appearance, in a song of the field's demo
/// tempo (seconds).
pub fn on_screen(s: &Settings) -> f64 {
    let timing = ddi_chart::TimingMap::constant(ddi_render_bpm(), 0.0);
    ddi_engine::battle::reading_horizon(&s.play_options(None), &timing, 0.0, 8.0)
}

/// The field's demo tempo (`ddi_render::field_preview::BPM`, which the
/// live tiles scroll at; the UI does not depend on the renderer).
fn ddi_render_bpm() -> f64 {
    150.0
}

/// The notes Speed's picture shows: quarters stepping across four lanes
/// below the receptors at the top, a beat `speed` lane widths apart (an
/// x-mod's arrow heights a beat), repeating far enough that the picture is
/// always full however slow.
pub fn speed_phrase(speed: f32, size: [f32; 2]) -> ddi_engine::demo::Phrase {
    use ddi_engine::demo::{Phrase, PhraseNote};
    const B: i64 = ddi_chart::TICKS_PER_BEAT;
    let [w, h] = size;
    let share = 0.25;
    let arrow = w * share;
    let receptors = (0.62 * arrow / h).min(0.2);
    let tall = h / arrow;
    // A period of whole bars at least the picture's height.
    let beat = speed.max(0.05);
    let beats = ((((tall / beat).ceil() as i64) + 3) / 4).max(1) * 4;
    let steps = [0u8, 1, 2, 3, 2, 1, 3, 0];
    let notes = (0..beats)
        .map(|k| PhraseNote {
            tick: k * B,
            lane: steps[(k % 8) as usize],
            end: None,
            alpha: 1.0,
            mine: false,
        })
        .collect();
    Phrase {
        notes,
        lane: share,
        receptors,
        lead: 0.0,
        beat,
        period: Some(beats * B),
    }
}

/// Speed's still: the field alone in the player's skin, Single, read
/// downwards, the notes alone (no Appearance or cover hiding them).
fn speed_still(s: &Settings) -> StillPicture {
    let mut settings = s.clone();
    settings.style = "dance-single".into();
    settings.reverse = false;
    super::options_choosers::plain_notes(&mut settings);
    let phrase = speed_phrase(s.speed as f32, SPEED_PICTURE);
    StillPicture {
        settings,
        phrase: Some(phrase),
        over: None,
        generated: false,
        scene: None,
    }
}

/// A cover height's still: notes travelling down the lanes under the
/// cover (`sudden`'s or Hidden+'s alone) at the height in `s`.
fn cover_still(s: &Settings, sudden: bool) -> StillPicture {
    use ddi_engine::CoverMode;
    let mut settings = s.clone();
    settings.style = "dance-single".into();
    settings.reverse = false;
    settings.appearance = Default::default();
    settings.lane_cover.mode = if sudden { CoverMode::Sudden } else { CoverMode::Hidden };
    StillPicture {
        settings,
        phrase: Some(super::options_choosers::travel(4, COVER_PICTURE)),
        over: None,
        generated: false,
        scene: None,
    }
}

/// The seconds of sound the waveform shows, the newest at its right.
const WAVE_SECONDS: f64 = 3.0;
/// Points the curves pass through across it.
const WAVE_POINTS: usize = 72;

/// What the volumes' preview sounds like (round PX-B), `size` around its
/// middle: the waveform of the last [`WAVE_SECONDS`] heard, the newest at
/// the right edge, each sound's envelope mirrored about the middle line in
/// smooth curves ([`crate::look::curve`]): the music, the announcer's
/// voice over it, the game's own sounds (a clap, a mine) over both; each
/// at the level heard, on a scale of decibels (silence the middle line,
/// full scale the picture's height). From what the shell plays, as heard
/// (`crate::state::sound_preview::heard`) while it moves (`seconds` past
/// 0); standing still (a card, reduced motion) a still wave at `levels`;
/// moving with nothing heard (not decoded yet, the browser refused it),
/// the middle line alone.
fn waves(env: &Env, [w, h]: [f32; 2], levels: crate::state::sound_preview::Levels, seconds: f64) -> Actor {
    use crate::state::sound_preview::{Track, heard, shown};
    use ddi_actor::GraphFill;
    use ddi_actor::curve::Style;
    let half = h * 0.4;
    let x = [-w * 0.44, w * 0.44];
    let mut c = vec![piece("Middle", [w * 0.88, 1.0], [0.0, 0.0], alpha(env.color("Muted"), 0.6), 0.0)];
    let mut n = WAVE_POINTS;
    // Each track's half-heights across, oldest first.
    let tracks: Vec<(Track, Vec<f32>)> = if seconds > 0.0 {
        let Some(heard) = heard() else {
            return frame("Waves", c);
        };
        [Track::Music, Track::Voice, Track::Events]
            .into_iter()
            .map(|t| {
                let v = (0..n)
                    .map(|k| {
                        let ago = WAVE_SECONDS * (1.0 - k as f64 / (n - 1) as f64);
                        shown(heard.level(t, ago)) * half
                    })
                    .collect();
                (t, v)
            })
            .collect()
    } else {
        // A still wave: a phrase of music under a word, at the levels, in
        // fewer points (a card's picture is small).
        n = 26;
        let music = shown(levels.volume * 0.7);
        let voice = shown(levels.volume * levels.voice * 0.8);
        let at = |k: usize, f: &dyn Fn(f32) -> f32| f(k as f32 / (n - 1) as f32);
        let m: Vec<f32> = (0..n)
            .map(|k| {
                at(k, &|u| {
                    let beat = (u * 6.0 * std::f32::consts::PI).sin().abs();
                    (0.6 + 0.3 * beat + 0.1 * (u * 11.0).sin()) * music * half
                })
            })
            .collect();
        let v: Vec<f32> = (0..n)
            .map(|k| {
                at(k, &|u| {
                    let word = ((u - 0.62) / 0.24).clamp(-1.0, 1.0);
                    let shape = (1.0 - word * word).max(0.0);
                    shape * (0.8 + 0.2 * (u * 19.0).sin()) * voice * half
                })
            })
            .collect();
        vec![(Track::Music, m), (Track::Voice, v)]
    };
    let step = (x[1] - x[0]) / (n - 1) as f32;
    for (t, v) in &tracks {
        let (name, color) = match t {
            Track::Music => ("Music", env.color("Accent")),
            Track::Voice => ("Voice", env.color("Gold")),
            Track::Events => ("Events", env.color("Text")),
        };
        // Softened a little (no corner where a sound starts), then drawn
        // where it sounds: each stretch of it a curve of its own, from
        // the silence before it to the silence after.
        let v: Vec<f32> = (0..n)
            .map(|k| {
                let at = |d: isize| v[(k as isize + d).clamp(0, n as isize - 1) as usize];
                0.25 * at(-1) + 0.5 * at(0) + 0.25 * at(1)
            })
            .collect();
        let mut runs = Vec::new();
        let mut k = 0;
        while k < n {
            if v[k] <= 0.5 {
                k += 1;
                continue;
            }
            let from = k.saturating_sub(1);
            while k < n && v[k] > 0.5 {
                k += 1;
            }
            runs.push((from, k.min(n - 1)));
        }
        for (r, (a, b)) in runs.into_iter().enumerate() {
            if b <= a {
                continue;
            }
            let part = &v[a..=b];
            let span = [x[0] + step * a as f32, x[0] + step * b as f32];
            let fill = Style {
                stroke: 0.0,
                fill: GraphFill::Mirrored,
                base: 0.0,
            };
            c.push(crate::look::curve(&format!("{name}Fill{r}"), part, span, fill, alpha(color, 0.3)));
            // Its edges, a stroke along each.
            let line = Style {
                stroke: (h * 0.005).max(0.8),
                fill: GraphFill::None,
                base: 0.0,
            };
            let up: Vec<f32> = part.iter().map(|y| -y).collect();
            c.push(crate::look::curve(&format!("{name}Top{r}"), &up, span, line, color));
            c.push(crate::look::curve(&format!("{name}Bottom{r}"), part, span, line, color));
        }
    }
    frame("Waves", c)
}

/// The screen (16:9), the field in its middle and the hand's frame,
/// `width` and `height` percent of the screen, aligned to the bottom.
fn hand_frame(env: &Env, [w, h]: [f32; 2], width: u8, height: u8, cx: &mut crate::screen::Cx) -> Actor {
    let sw = (w * 0.92).min(h * 0.92 * 16.0 / 9.0);
    let sh = sw * 9.0 / 16.0;
    let mut c = vec![piece("Screen", [sw, sh], [0.0, 0.0], env.color("Play.Field"), 4.0)];
    c.extend(ring("Edge", [sw, sh], [0.0, 0.0], 1.2, env.color("Line2")));
    // The field: four lanes in the middle, its targets near the top.
    let lane = sh * 0.11;
    for l in 0..4 {
        let x = (l as f32 - 1.5) * lane;
        c.extend(ring(&format!("Target{l}"), [lane * 0.8, lane * 0.8], [x, -sh * 0.38], 1.0, env.color("Secondary")));
    }
    let fw = sw * f32::from(width) / 100.0;
    let fh = sh * f32::from(height) / 100.0;
    let margin = sh * 0.03;
    let fy = sh / 2.0 - margin - fh / 2.0;
    c.push(piece("Frame", [fw, fh], [0.0, fy], alpha(env.color("Accent"), 0.16), 3.0));
    c.extend(ring("FrameEdge", [fw, fh], [0.0, fy], 2.0, env.color("Accent")));
    let mut hand = super::options_cards_art::hand(env, [fw.min(fh * 1.4), fh], true, cx);
    call(&mut hand, "y", &[fy]);
    c.push(hand);
    frame("HandFrame", c)
}

/// The chat behind the lanes at `opacity` (0 to 1): the lanes and their
/// targets, messages across them at that opacity.
fn chat(env: &Env, [w, h]: [f32; 2], opacity: f32) -> Actor {
    let mut c = vec![piece("Ground", [w, h], [0.0, 0.0], env.color("Play.Field"), 8.0)];
    let fw = w * 0.4;
    c.push(piece("Lanes", [fw, h], [0.0, 0.0], alpha(env.color("Ground"), 0.7), 0.0));
    for l in 0..4 {
        let x = -fw / 2.0 + (l as f32 + 0.5) * fw / 4.0;
        c.extend(ring(&format!("Target{l}"), [fw * 0.18, fw * 0.18], [x, -h * 0.36], 1.0, env.color("Secondary")));
    }
    let line = (h * 0.06).max(3.0);
    for (k, (x, name, text, color)) in [
        (-0.3f32, 0.12f32, 0.3f32, "Accent"),
        (0.05, 0.1, 0.36, "Gold"),
        (-0.15, 0.14, 0.26, "Attack.Line"),
        (0.12, 0.09, 0.32, "Accent"),
    ]
    .into_iter()
    .enumerate()
    {
        let y = -h * 0.18 + k as f32 * h * 0.17;
        let x0 = w * x - w * (name + text) / 2.0;
        c.push(piece(&format!("Name{k}"), [w * name, line], [x0 + w * name / 2.0, y], alpha(env.color(color), opacity), line / 2.0));
        let tx = x0 + w * name + w * 0.02;
        c.push(piece(&format!("Text{k}"), [w * text, line], [tx + w * text / 2.0, y], alpha(env.color("Text"), opacity * 0.9), line / 2.0));
    }
    frame("Chat", c)
}

/// The Start button as the start prompt shows it, its background filling
/// as the countdown of `total` seconds runs, `seconds` in (round over and
/// over, a second's pause between; full and still at 0); Off, unfilled.
fn countdown(env: &Env, [w, h]: [f32; 2], total: f32, seconds: f64) -> Actor {
    let bw = w * 0.7;
    let bh = (h * 0.34).min(64.0);
    let mut c = vec![piece("Button", [bw, bh], [0.0, 0.0], env.color("Plate2"), bh * 0.22)];
    c.extend(ring("Edge", [bw, bh], [0.0, 0.0], 1.4, env.color("Line2")));
    if total > 0.0 {
        let cycle = f64::from(total) + 1.0;
        let t = if seconds > 0.0 { (seconds % cycle) as f32 } else { total };
        let f = (t / total).clamp(0.0, 1.0);
        if f > 0.0 {
            c.push(piece("Fill", [bw * f, bh], [-bw / 2.0 + bw * f / 2.0, 0.0], alpha(env.color("Accent"), 0.55), bh * 0.22));
        }
    }
    let mut label = env.text("Label", &ddi_l10n::msg::prompt::start(), (bh * 0.42).min(22.0), 700, "Text");
    call(&mut label, "maxwidth", &[bw - 16.0]);
    c.push(label);
    frame("Countdown", c)
}

/// A match's stages: `n` boxes in rows; none (Open) a row that fades out
/// with no end.
fn stages(env: &Env, [w, h]: [f32; 2], n: usize) -> Actor {
    let open = n == 0;
    let count = if open { 12 } else { n };
    let per = 8usize;
    let rows = count.div_ceil(per);
    let gap = w * 0.02;
    let s = ((w * 0.9 - gap * (per - 1) as f32) / per as f32).min(h * 0.8 / rows as f32 - gap);
    let mut c = Vec::new();
    for k in 0..count {
        let (r, col) = (k / per, k % per);
        let in_row = (count - r * per).min(per);
        let x = -(in_row as f32 * (s + gap) - gap) / 2.0 + s / 2.0 + col as f32 * (s + gap);
        let y = -(rows as f32 * (s + gap) - gap) / 2.0 + s / 2.0 + r as f32 * (s + gap);
        let fade = if open { 1.0 - k as f32 / count as f32 } else { 1.0 };
        c.push(piece(&format!("Stage{k}"), [s, s], [x, y], alpha(env.color("Secondary"), fade), s * 0.18));
    }
    frame("Stages", c)
}

/// A room's list of `n` songs at most: a dot a song, ten a row.
fn songs(env: &Env, [w, h]: [f32; 2], n: usize) -> Actor {
    let per = 10usize;
    let rows = 10usize;
    let s = (w * 0.8 / per as f32).min(h * 0.86 / rows as f32);
    let mut c = Vec::new();
    for k in 0..per * rows {
        let (r, col) = (k / per, k % per);
        let x = (col as f32 - (per as f32 - 1.0) / 2.0) * s;
        let y = (r as f32 - (rows as f32 - 1.0) / 2.0) * s;
        let color = if k < n { env.color("Accent") } else { alpha(env.color("Line2"), 0.6) };
        c.push(piece(&format!("Song{k}"), [s * 0.6, s * 0.6], [x, y], color, s * 0.3));
    }
    frame("Songs", c)
}

/// `n` shocks in four lanes under their targets.
fn shocks(env: &Env, [w, h]: [f32; 2], n: usize) -> Actor {
    let fw = w * 0.7;
    let lane = fw / 4.0;
    let mut c = Vec::new();
    for l in 0..4 {
        let x = -fw / 2.0 + (l as f32 + 0.5) * lane;
        c.extend(ring(&format!("Target{l}"), [lane * 0.78, lane * 0.78], [x, -h * 0.38], 1.2, env.color("Secondary")));
    }
    let violet = env.color("Attack.Line");
    for k in 0..n {
        let l = [0usize, 2, 1, 3, 2, 0, 3, 1][k % 8];
        let x = -fw / 2.0 + (l as f32 + 0.5) * lane;
        let y = -h * 0.2 + k as f32 * h * 0.62 / 8.0;
        let mut d = piece(&format!("Shock{k}"), [lane * 0.5, lane * 0.5], [x, y], violet, lane * 0.08);
        call(&mut d, "rotationz", &[45.0]);
        c.push(d);
    }
    frame("Shocks", c)
}

/// Attacks waiting against one player: a field and `n` attacks' arrows
/// coming at it (no limit: more of them, fading).
fn at_once(env: &Env, [w, h]: [f32; 2], n: Option<usize>) -> Actor {
    let fw = w * 0.22;
    let fh = h * 0.8;
    let mut c = ring("Field", [fw, fh], [w * 0.3, 0.0], 1.4, env.color("Line2"));
    let count = n.unwrap_or(6);
    let violet = env.color("Attack.Line");
    let thick = (h * 0.025).max(2.0);
    for k in 0..count {
        let y = (k as f32 - (count as f32 - 1.0) / 2.0) * h * 0.13;
        let fade = if n.is_none() { 1.0 - k as f32 * 0.14 } else { 1.0 };
        let color = alpha(violet, fade);
        let a = [-w * 0.42, y];
        let b = [w * 0.3 - fw / 2.0 - w * 0.03, y];
        c.push(bar(&format!("Attack{k}"), a, b, thick, color));
        c.push(bar(&format!("Head{k}a"), [b[0] - thick * 3.0, y - thick * 2.4], b, thick, color));
        c.push(bar(&format!("Head{k}b"), [b[0] - thick * 3.0, y + thick * 2.4], b, thick, color));
    }
    frame("AtOnce", c)
}
