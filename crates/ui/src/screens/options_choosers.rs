//! Options' choosers (`docs/plans/ui-levels.md`, 4.4 and stage 5):
//! which rows open one ([`kind`]) and what its tiles show ([`spec`]),
//! each choice drawn from the settings that choice gives
//! ([`OptionsModel::preview_settings_with`]), so that a tile shows the
//! player's own other options (their skin, their background's brightness,
//! their style).
//!
//! - **Arrows** (`noteskin`) and a skin's parameter that asks for it
//!   (`Preview=Tiles`: Infinito's Note colors): stills of the field
//!   preview, one a choice.
//! - **Behind the field** (`bg_brightness`, `field_filter`, from either
//!   row): two strips of stills, the brightness's and the darkening's.
//! - **Limit jumps** (`at_once`), and its neighbors Fewer notes (`cut`)
//!   and No long notes (`no_holds`): one short phrase of notes drawn by
//!   the 2D pass, as the game's own transform leaves it under each
//!   choice ([`ddi_engine::transform::apply`]), the notes left out faint.
//! - **Judgment words** (`ddi.words`): DDI's words in their tiers' colors.
//! - **Touch controls** (`touch_controls`, `touch_size`, `touch_hand`):
//!   a phone held upright with the controls placed as play places them
//!   ([`crate::touch_controls::plan`]).

use std::rc::Rc;

use ddi_chart::{Layout, Note, NoteKind, Tick};
use ddi_engine::transform::{self, TransformOptions};
use ddi_l10n::msg::options as m;

use super::Env;
use super::chooser::{Group, Picture, Spec, StillPicture, Tile};
use super::options_model::OptionsModel;
use crate::look::{call, quad};
use crate::screen::Cx;
use crate::state::settings::{BUNDLED, Settings};

/// How a row's chooser draws its tiles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The arrows: a still of the field a choice (`noteskin`).
    Arrows,
    /// A skin's parameter: a still a choice (Note colors).
    Param,
    /// Background brightness and Darken behind the arrows together.
    Behind,
    /// A phrase of notes as the choice leaves it.
    Phrase,
    /// DDI's judgment words.
    Words,
    /// The touch controls on a phone.
    Touch,
}

/// The chooser row `id` opens, if any.
pub fn kind(model: &OptionsModel, id: &str) -> Option<Kind> {
    Some(match id {
        "noteskin" => Kind::Arrows,
        "bg_brightness" | "field_filter" => Kind::Behind,
        "at_once" | "cut" | "no_holds" => Kind::Phrase,
        "ddi.words" => Kind::Words,
        "touch_controls" | "touch_size" | "touch_hand" => Kind::Touch,
        _ if model.param_has_tiles(id) => Kind::Param,
        _ => return None,
    })
}

/// The values of Background brightness a strip offers (Off, 20, 40, 60
/// and 100 %), with the one chosen where it is another.
const BRIGHTNESS: [usize; 5] = [0, 4, 8, 12, 20];

/// Row `id`'s chooser on `model`'s settings.
pub fn spec(model: &OptionsModel, id: &str) -> Option<Spec> {
    let kind = kind(model, id)?;
    let row = |id: &str| {
        model
            .rows_by_id(&[id])
            .next()
            .filter(|r| !r.values().is_empty())
    };
    let main = row(id)?;
    let still = |id: &str, i: usize| StillPicture::field(model.preview_settings_with(id, i));
    let one = |id: &str, chosen: usize| Group {
        id: id.to_string(),
        heading: None,
        chosen,
    };
    let mut spec = Spec {
        title: main.label.clone(),
        lead: main.description.clone(),
        legend: String::new(),
        groups: vec![one(id, main.index)],
        tiles: Vec::new(),
        // Two rows of them over the rows' room at 1280×720.
        picture: [170.0, 186.0],
        columns: 0,
    };
    match kind {
        Kind::Arrows => {
            for (i, label) in main.values().iter().enumerate() {
                let key = model.arrows_skin(i);
                let note = match &key {
                    Some(k) if !k.starts_with(BUNDLED) => {
                        m::chooser_imported(model.world.platform.l10n()).into()
                    }
                    _ => String::new(),
                };
                // A bundled skin's name without the list's "(with the
                // game)": the tiles say only where a skin came from
                // otherwise.
                let label = match &key {
                    Some(k) if k.starts_with(BUNDLED) => label
                        .strip_suffix(ddi_noteskin::bundled::BUNDLED_SUFFIX)
                        .unwrap_or(label)
                        .to_string(),
                    _ => label.clone(),
                };
                spec.tiles.push(Tile {
                    group: 0,
                    value: i,
                    label,
                    note,
                    picture: still(id, i),
                });
            }
        }
        Kind::Param => {
            spec.picture = [220.0, 260.0];
            spec.columns = 3;
            for (i, label) in main.values().iter().enumerate() {
                spec.tiles.push(Tile {
                    group: 0,
                    value: i,
                    label: label.clone(),
                    note: String::new(),
                    picture: still(id, i),
                });
            }
        }
        Kind::Behind => {
            let (bright, filter) = (row("bg_brightness")?, row("field_filter")?);
            spec.title = m::chooser_behind().into();
            spec.lead = m::chooser_behind_lead().into();
            // Both strips whole over the rows' room at 1280×720.
            spec.picture = [150.0, 156.0];
            spec.columns = 5;
            spec.groups = vec![
                Group {
                    heading: Some(bright.label.clone()),
                    ..one("bg_brightness", bright.index)
                },
                Group {
                    heading: Some(filter.label.clone()),
                    ..one("field_filter", filter.index)
                },
            ];
            let mut values: Vec<usize> = BRIGHTNESS
                .into_iter()
                .filter(|&i| i < bright.values().len())
                .collect();
            if !values.contains(&bright.index) {
                values.push(bright.index);
                values.sort_unstable();
            }
            for i in values {
                spec.tiles.push(Tile {
                    group: 0,
                    value: i,
                    label: bright.values()[i].clone(),
                    note: String::new(),
                    picture: still("bg_brightness", i),
                });
            }
            for (i, label) in filter.values().iter().enumerate() {
                spec.tiles.push(Tile {
                    group: 1,
                    value: i,
                    label: label.clone(),
                    note: String::new(),
                    picture: still("field_filter", i),
                });
            }
        }
        Kind::Phrase => {
            spec.picture = PHRASE_PICTURE;
            spec.columns = 3;
            spec.legend = m::chooser_left_out().into();
            let notes = phrase(id);
            let cuts: Vec<TransformOptions> = (0..main.values().len())
                .map(|i| model.preview_settings_with(id, i).transform)
                .collect();
            // The rows some choice changes: marked in every tile alike.
            let rows = Rc::new(rows_changed(&notes, &cuts));
            for (i, label) in main.values().iter().enumerate() {
                let mut settings = model.preview_settings_with(id, i);
                // The phrase is Single's, read downwards.
                settings.style = "dance-single".into();
                settings.reverse = false;
                let kept = kept_by(&notes, &cuts[i]);
                let phrase = phrase_still(&notes, &kept);
                let over = {
                    let (notes, kept, rows, phrase) =
                        (notes.clone(), kept.clone(), rows.clone(), phrase.clone());
                    let mark = phrase_mark();
                    Rc::new(move |env: &Env, size: [f32; 2], _: &mut Cx| {
                        mark_phrase(env, mark, &phrase, &notes, &kept, &rows, size)
                    }) as super::chooser::DrawFn
                };
                spec.tiles.push(Tile {
                    group: 0,
                    value: i,
                    label: label.clone(),
                    note: String::new(),
                    picture: Picture::Still(Box::new(StillPicture {
                        settings,
                        phrase: Some(phrase),
                        over: Some(over),
                    })),
                });
            }
        }
        Kind::Words => {
            spec.picture = [210.0, 230.0];
            spec.columns = 4;
            for (i, label) in main.values().iter().enumerate() {
                let words = model.preview_settings_with(id, i).judgment_words.words();
                spec.tiles.push(Tile {
                    group: 0,
                    value: i,
                    label: label.clone(),
                    note: String::new(),
                    picture: Picture::Drawn(Rc::new(move |env, size, _| {
                        draw_words(env, words, size)
                    })),
                });
            }
        }
        Kind::Touch => {
            spec.title = row("touch_controls").map_or(spec.title, |r| r.label);
            spec.lead = row("touch_controls").map_or(spec.lead, |r| r.description);
            spec.picture = [132.0, 240.0];
            spec.columns = 3;
            spec.groups.clear();
            let layout = style_layout(&model.settings);
            let odd = layout.lane_count() % 2 == 1;
            let ids: &[&str] = if odd {
                &["touch_controls", "touch_size", "touch_hand"]
            } else {
                &["touch_controls", "touch_size"]
            };
            for (g, rid) in ids.iter().enumerate() {
                let Some(r) = row(rid) else {
                    continue;
                };
                spec.groups.push(Group {
                    heading: Some(r.label.clone()),
                    ..one(rid, r.index)
                });
                for (i, label) in r.values().iter().enumerate() {
                    let s = model.preview_settings_with(rid, i);
                    let layout = layout.clone();
                    spec.tiles.push(Tile {
                        group: g,
                        value: i,
                        label: label.clone(),
                        note: String::new(),
                        picture: Picture::Drawn(Rc::new(move |env, size, cx| {
                            draw_touch(env, &layout, &s, size, cx)
                        })),
                    });
                }
            }
            if spec.groups.is_empty() {
                return None;
            }
        }
    }
    Some(spec)
}

/// The layout the settings' style plays (Single where it is not one of
/// the game's own).
fn style_layout(s: &Settings) -> Layout {
    Layout::builtin(&s.style).unwrap_or_else(Layout::dance_single)
}

/// The phrase of Single notes a row's tiles show, over two or three beats: for
/// Limit jumps single notes, pairs and a group of three; for Fewer notes
/// notes on the beat, between beats and between those; for No long notes
/// two long notes among taps.
fn phrase(id: &str) -> Vec<Note> {
    const B: i64 = ddi_chart::TICKS_PER_BEAT;
    let tap = |tick: i64, lane: u8| Note::new(Tick(tick), lane, NoteKind::Tap);
    match id {
        // Over two beats, the sixteenths apart enough to read.
        "cut" => vec![
            tap(0, 0),
            tap(B / 4, 1),
            tap(B / 2, 2),
            tap(3 * B / 4, 1),
            tap(B, 3),
            tap(3 * B / 2, 0),
            tap(2 * B, 2),
        ],
        "no_holds" => vec![
            Note::new(
                Tick(0),
                0,
                NoteKind::HoldHead {
                    end: Tick(3 * B / 2),
                },
            ),
            tap(B / 2, 2),
            tap(B, 3),
            tap(3 * B / 2, 1),
            Note::new(Tick(2 * B), 3, NoteKind::HoldHead { end: Tick(3 * B) }),
            tap(5 * B / 2, 0),
        ],
        // A single, a pair, a single, three at once, a single, a pair.
        _ => vec![
            tap(0, 0),
            tap(B / 2, 1),
            tap(B / 2, 2),
            tap(B, 3),
            tap(3 * B / 2, 0),
            tap(3 * B / 2, 1),
            tap(3 * B / 2, 3),
            tap(2 * B, 2),
            tap(5 * B / 2, 0),
            tap(5 * B / 2, 3),
        ],
    }
}

/// A phrase tile's picture (virtual pixels, before a layout shrinks it,
/// which keeps its shape).
const PHRASE_PICTURE: [f32; 2] = [190.0, 290.0];

/// How a phrase's tiles mark the rows a choice changes (the maintainer
/// chooses: `docs/plans/ui-levels.md`, section 16).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhraseMark {
    /// Each note of those rows ringed: in the accent while its row is as
    /// it was, faintly where the choice changed the row.
    Outline,
    /// Everything but those rows darkened.
    Darken,
}

/// The mark the phrases are drawn with: the rings, which read more
/// plainly than the darkening over a real skin's notes on a dark ground
/// (pictures of both, 2026-11-29).
pub const PHRASE_MARK: PhraseMark = PhraseMark::Outline;

thread_local! {
    /// The mark drawn, where a test or a picture sets another.
    static MARK: std::cell::Cell<PhraseMark> = const { std::cell::Cell::new(PHRASE_MARK) };
}

/// Draws the phrases with `mark` on this thread from now on (pictures of
/// both for the maintainer, tests).
pub fn set_phrase_mark(mark: PhraseMark) {
    MARK.with(|m| m.set(mark));
}

fn phrase_mark() -> PhraseMark {
    MARK.with(std::cell::Cell::get)
}

/// What the game's own transform keeps of `notes` under `cut` (no turn:
/// the lanes stay), as a play's would.
fn kept_by(notes: &[Note], cut: &TransformOptions) -> Vec<Note> {
    let opts = TransformOptions {
        turn: transform::Turn::Off,
        ..*cut
    };
    transform::apply(notes, &Layout::dance_single(), &opts, 0).notes
}

/// A row's notes as `(lane, long)`, sorted.
fn row_of(notes: &[Note], tick: Tick) -> Vec<(u8, bool)> {
    let mut v: Vec<(u8, bool)> = notes
        .iter()
        .filter(|n| n.tick == tick)
        .map(|n| (n.lane, n.kind.hold_end().is_some()))
        .collect();
    v.sort_unstable();
    v
}

/// The rows (by tick) some choice of `cuts` changes.
fn rows_changed(notes: &[Note], cuts: &[TransformOptions]) -> Vec<Tick> {
    let mut ticks: Vec<Tick> = notes.iter().map(|n| n.tick).collect();
    ticks.dedup();
    let kept: Vec<Vec<Note>> = cuts.iter().map(|c| kept_by(notes, c)).collect();
    ticks
        .into_iter()
        .filter(|&t| kept.iter().any(|k| row_of(k, t) != row_of(notes, t)))
        .collect()
}

/// The phrase drawn for a choice that keeps `kept` of `notes`: each note
/// as the skin draws it, those left out faint (a long note made a tap: its
/// body faint under its head), the faint ones first.
fn phrase_still(notes: &[Note], kept: &[Note]) -> ddi_engine::demo::Phrase {
    use ddi_engine::demo::{Phrase, PhraseNote};
    const FAINT: f32 = 0.22;
    let mut faint = Vec::new();
    let mut bright = Vec::new();
    for n in notes {
        let end = n.kind.hold_end().map(|e| e.0);
        let note = |end, alpha| PhraseNote {
            tick: n.tick.0,
            lane: n.lane,
            end,
            alpha,
        };
        match kept.iter().find(|k| k.tick == n.tick && k.lane == n.lane) {
            None => faint.push(note(end, FAINT)),
            Some(k) if end.is_some() && k.kind.hold_end().is_none() => {
                faint.push(note(end, FAINT));
                bright.push(note(None, 1.0));
            }
            Some(_) => bright.push(note(end, 1.0)),
        }
    }
    faint.extend(bright);
    let last = notes
        .iter()
        .map(|n| n.kind.hold_end().unwrap_or(n.tick).0)
        .max()
        .unwrap_or(1)
        .max(1) as f32;
    let [w, h] = PHRASE_PICTURE;
    let (lane, receptors, lead) = (0.2, 0.1, 1.15);
    let arrow = w * lane;
    let beats = last / ddi_chart::TICKS_PER_BEAT as f32;
    let beat = ((h * (1.0 - receptors) - (lead + 0.7) * arrow) / arrow / beats).max(0.5);
    Phrase {
        notes: faint,
        lane,
        receptors,
        lead,
        beat,
    }
}

/// What a phrase's tile shows over its still, `size` across around its
/// middle: under [`PhraseMark::Outline`] a ring round each note of the
/// rows some choice changes (in the accent where this one keeps the row
/// as it is, faint where it changes it), under [`PhraseMark::Darken`]
/// everything but those rows darkened.
fn mark_phrase(
    env: &Env,
    mark: PhraseMark,
    phrase: &ddi_engine::demo::Phrase,
    notes: &[Note],
    kept: &[Note],
    rows: &[Tick],
    size: [f32; 2],
) -> ddi_actor::Actor {
    let lanes = 4;
    let [arrow, ..] = phrase.place(size, lanes);
    let at = |lane: u8, tick: Tick| {
        let [x, y] = phrase.at(size, lanes, lane, tick.0);
        [x - size[0] / 2.0, y - size[1] / 2.0]
    };
    let mut parts = Vec::new();
    match mark {
        PhraseMark::Outline => {
            let accent = env.color("Accent");
            for &t in rows {
                let same = row_of(kept, t) == row_of(notes, t);
                for (lane, _) in row_of(kept, t) {
                    let color = if same { accent } else { [1.0, 1.0, 1.0, 0.3] };
                    let mut ring = quad("", [arrow * 1.02, arrow * 1.02], color);
                    call(&mut ring, "cornerradius", &[arrow * 0.26]);
                    call(&mut ring, "outline", &[(arrow * 0.06).max(1.5)]);
                    call(&mut ring, "xy", &at(lane, t));
                    parts.push(ring);
                }
            }
        }
        PhraseMark::Darken => {
            // The bands the rows take (a long note's down to its tail),
            // merged, and the darkening around them.
            let half = arrow * 0.62;
            let mut bands: Vec<[f32; 2]> = rows
                .iter()
                .map(|&t| {
                    let y = at(0, t)[1];
                    let tail = notes
                        .iter()
                        .filter(|n| n.tick == t)
                        .filter_map(|n| n.kind.hold_end())
                        .map(|e| at(0, e)[1])
                        .fold(y, f32::max);
                    [y - half, tail + half]
                })
                .collect();
            bands.sort_by(|a, b| a[0].total_cmp(&b[0]));
            let mut merged: Vec<[f32; 2]> = Vec::new();
            for b in bands {
                match merged.last_mut() {
                    Some(m) if b[0] <= m[1] => m[1] = m[1].max(b[1]),
                    _ => merged.push(b),
                }
            }
            let [w, h] = size;
            let mut from = -h / 2.0;
            let dim = [0.0, 0.0, 0.0, 0.62];
            for [a, b] in merged
                .into_iter()
                .chain(std::iter::once([h / 2.0, h / 2.0]))
            {
                let (a, b) = (a.max(-h / 2.0), b.min(h / 2.0));
                if a > from {
                    let mut q = quad("", [w, a - from], dim);
                    call(&mut q, "xy", &[0.0, (from + a) / 2.0]);
                    parts.push(q);
                }
                from = from.max(b);
            }
        }
    }
    let mut f = super::frame("Mark", parts);
    f.decoration = true;
    f
}

/// DDI's judgment words as `words` shows them, in their tiers' colors as
/// the play draws them: the best word, each tier's early and late words
/// side by side, then the miss's.
fn draw_words(env: &Env, words: ddi_l10n::judgments::Words, size: [f32; 2]) -> ddi_actor::Actor {
    use ddi_engine::rules::colors::DDI;
    use ddi_l10n::judgments::{Word, Words};
    let base = ddi_engine::rules::presets::ddi().names;
    let language = match words {
        Words::English => None,
        Words::Game => Some(ddi_l10n::current()),
        Words::In(l) => Some(l),
    };
    let names = language
        .and_then(|l| {
            base.shown(|tier, late| {
                let w = match (tier, late) {
                    (0, _) => Word::W0,
                    (1..=5, false) => Word::Early(tier),
                    (1..=5, true) => Word::Late(tier),
                    (6, _) => Word::Miss,
                    (7, _) => Word::Boo,
                    (8, _) => Word::Held,
                    _ => Word::Dropped,
                };
                Some(ddi_l10n::in_language(l, || String::from(w.message())))
            })
        })
        .unwrap_or_else(|| base.clone());
    let best = names
        .w0
        .as_ref()
        .map_or_else(|| names.tiers[0].clone(), |(inside, _)| inside.clone());
    let early = names.early.clone().unwrap_or_else(|| names.tiers.clone());
    let [w, h] = size;
    let line = ((h - 16.0) / 7.0).min(28.0);
    // As large as the line allows, smaller where a word would not fit
    // its half of the tile (one size for the whole tile).
    let widest = early
        .iter()
        .chain(names.tiers.iter())
        .map(|w| crate::look::mono_width(w, 10.0) / 10.0)
        .fold(0.0f32, f32::max)
        .max(0.1);
    let font = (line * 0.62).min(16.0).min((w / 2.0 - 12.0) / widest);
    let mut parts = Vec::new();
    let mut put = |text: &str, color: [f32; 4], x: f32, y: f32, room: f32| {
        let mut t = env.text("", &ddi_l10n::UiText::data(text), font, 800, "Text");
        call(&mut t, "diffuse", &color);
        crate::look::ellipsized(&mut t, room);
        call(&mut t, "xy", &[x, y]);
        parts.push(t);
    };
    let y0 = -h / 2.0 + 8.0 + line / 2.0;
    put(&best, DDI.w0, 0.0, y0, w - 16.0);
    for i in 0..5 {
        let y = y0 + (i + 1) as f32 * line;
        let color = DDI.tiers[i];
        put(&early[i], color, -w / 4.0 + 2.0, y, w / 2.0 - 10.0);
        put(&names.tiers[i], color, w / 4.0 - 2.0, y, w / 2.0 - 10.0);
    }
    put(
        &names.tiers[5],
        DDI.tiers[5],
        0.0,
        y0 + 6.0 * line,
        w - 16.0,
    );
    let mut f = super::frame("Words", parts);
    f.decoration = true;
    f
}

/// The touch controls `s` chooses for `layout` on a phone held upright,
/// `size` across, as play places them: the screen's outline, the
/// receptors where the field has them, then the buttons or the pad (the
/// columns for the old style) with their lanes' glyphs.
fn draw_touch(
    env: &Env,
    layout: &Layout,
    s: &Settings,
    size: [f32; 2],
    cx: &mut Cx,
) -> ddi_actor::Actor {
    use crate::touch_controls::{self as tc, Choice};
    // A common phone's screen (CSS pixels), held upright.
    const PHONE: [f32; 2] = [390.0, 844.0];
    let [w, h] = size;
    let k = ((w - 8.0) / PHONE[0]).min((h - 8.0) / PHONE[1]);
    let [pw, ph] = [PHONE[0] * k, PHONE[1] * k];
    let line = env.color("Line2");
    let mut parts = Vec::new();
    let mut screen = quad("", [pw + 4.0, ph + 4.0], line);
    call(&mut screen, "cornerradius", &[14.0]);
    parts.push(screen);
    let mut inside = quad("", [pw, ph], env.color("Preview"));
    call(&mut inside, "cornerradius", &[12.0]);
    parts.push(inside);
    let at = |x: f32, y: f32| [x * k - pw / 2.0, y * k - ph / 2.0];
    let texture = cx.texture(tc::glyphs::SOURCE, 256.0);
    // The field: its receptors a tenth of the height apart, near the top.
    let n = layout.lane_count();
    let arrow = (PHONE[0] - 40.0).min(PHONE[1] * 0.1 * n as f32) / n.max(1) as f32;
    let left = (PHONE[0] - arrow * n as f32) / 2.0;
    let order = tc::receptor_order(layout);
    for (col, &l) in order.iter().enumerate() {
        if let Some(g) = tc::glyph(layout, l) {
            let mut r = super::prompt_controls::glyph_sprite(
                g,
                texture,
                arrow * k * 0.8,
                [1.0, 1.0, 1.0, 0.4],
            );
            call(&mut r, "xy", &at(left + (col as f32 + 0.5) * arrow, 120.0));
            parts.push(r);
        }
    }
    let choice = Choice {
        style: s.touch_controls,
        hand: s.touch_hand,
        size: s.touch_size,
    };
    match tc::plan(
        layout,
        tc::Screen::new(PHONE, [47.0, 0.0, 34.0, 0.0]),
        choice,
    ) {
        Some(plan) => {
            for t in &plan.targets {
                let [x, y] = t.center();
                let [tw, th] = t.size();
                let lit = t.lane.is_some();
                let mut q = quad(
                    "",
                    [tw * k, th * k],
                    [1.0, 1.0, 1.0, if lit { 0.22 } else { 0.08 }],
                );
                call(&mut q, "cornerradius", &[(tw.min(th) * k * 0.18).max(1.0)]);
                call(&mut q, "xy", &at(x, y));
                parts.push(q);
                if let Some(g) = t.lane.and_then(|l| tc::glyph(layout, l)) {
                    let side = tw.min(th) * k * 0.7;
                    let mut a = super::prompt_controls::glyph_sprite(
                        g,
                        texture,
                        side,
                        [1.0, 1.0, 1.0, 0.9],
                    );
                    call(&mut a, "xy", &at(x, y));
                    parts.push(a);
                }
            }
        }
        // The old columns: the field's lanes down the whole screen.
        None => {
            for col in 0..n {
                let x = left + (col as f32 + 0.5) * arrow;
                let mut q = quad(
                    "",
                    [(arrow - 6.0) * k, (PHONE[1] - 200.0) * k],
                    [1.0, 1.0, 1.0, 0.1],
                );
                call(&mut q, "cornerradius", &[4.0]);
                call(&mut q, "xy", &at(x, 200.0 + (PHONE[1] - 200.0) / 2.0));
                parts.push(q);
            }
        }
    }
    let mut f = super::frame("Touch", parts);
    f.decoration = true;
    f
}
