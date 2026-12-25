//! What every row of Settings opens and what its card shows, held to a
//! record (`options_entries_before.tsv`): every row of every section at
//! both levels, out of a room and in one (CPU practice, an online room's
//! owner, co-host and guest), each row's whole definition by a digest, its
//! kind of chooser, what [`super::options_choosers::entry`] gives it (the
//! tiles, their words and stills, a dial's values), the start prompt's
//! chooser and the card's picture ([`super::options_shell::pictures`]),
//! what each of those pictures draws; and the start prompt's rows that
//! open a chooser. The record keeps a digest of each world's lines at each
//! level; the lines themselves are written beside it on request, to be
//! compared with those written before a change. Written before the
//! cleanup of 2026-12-01 (round S4A), which kept every line of it; again
//! on 2026-12-16 (round SE) for Song ending's two rows, every other line
//! the same but for the digests of what the settings' two new fields
//! are drawn with (stills, Show advanced settings' cards); again on
//! 2026-12-19 (round S10) for Announcer lines' row, its four word tiles,
//! and the voice's row, Off no longer among its tiles (one voice: no
//! tiles), every other line the same; again on 2026-12-20 (round RT)
//! for the settings' new field (`stage_results`), its blocks' counts the
//! same, their digests anew (the lines not compared with those before),
//! then for Battle → Stage results' row and its two word tiles, every
//! other line the same; then for General → Troubleshooting's Diagnostics
//! row (a button, no chooser, no card), every other line the same; again
//! on 2026-12-24 for desktop's Sound output row and its word tiles, every
//! other line the same but the first known device's row's own digest (the
//! group's heading is over the new row now); again on 2026-12-25 (round
//! SM2) for the digests alone: a frame's text names its clip's room;
//! write it again only on purpose, for a change that changes what a row opens:
//! `DDI_WRITE_OPTIONS_ENTRIES=<dir> cargo test -p ddi-ui --lib
//! options_entries_tests` (the record and the lines in `<dir>`).

use std::cell::RefCell;
use std::rc::Rc;

use ddi_platform::storage::{self, MemoryStore};

use super::Env;
use super::chooser::{Picture, Spec, StillPicture};
use super::data::Platform;
use super::dial::{DialPicture, DialSpec};
use super::options::CardPicture;
use super::options_choosers::{self as ch, Entry};
use super::options_model::{OptionsModel, World};
use super::room_tests::Three;
use crate::screen::Cx;
use crate::state::room::RoomClient;
use crate::state::settings::{Level, Settings};
use crate::testing::rounded;

const BEFORE: &str = include_str!("options_entries_before.tsv");

/// Row kind `kind` as the record names it: an On/Off row's `Switch`
/// whatever draws its sides (round S6B made that part of its kind, the
/// record written before).
fn kind_name(kind: Option<ch::Kind>) -> String {
    match kind {
        Some(ch::Kind::Switch(_)) => "Some(Switch)".into(),
        kind => format!("{kind:?}"),
    }
}

/// A short, stable digest of a text (FNV-1a).
fn digest(text: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// The worlds walked: Options as full as the model makes them, a new
/// player's on each shell, and in a room: practice, then an online room
/// as its owner, a co-host and a guest.
fn worlds(rooms: &mut Vec<Three>) -> Vec<(String, OptionsModel)> {
    let mut out: Vec<(String, OptionsModel)> = super::options_levels::tests::fullest()
        .into_iter()
        .map(|m| {
            (
                format!("full-{:?}-{}", m.world.platform, m.settings.ruleset),
                m,
            )
        })
        .collect();
    for platform in [Platform::Web, Platform::Desktop] {
        let world = World {
            platform,
            pads_supported: true,
            sample: super::options_model::Sample::Ready,
            folders: (platform == Platform::Desktop).then(|| vec!["/Songs".into()]),
            ..World::default()
        };
        out.push((
            format!("new-{platform:?}"),
            OptionsModel::new(Settings::default(), world),
        ));
    }
    let practice = RoomClient::shared(0, 1);
    practice.borrow_mut().set_rules_seen(true);
    out.push((
        "practice".into(),
        OptionsModel::new(Settings::default(), World::default()).with_room(practice),
    ));
    let t = Three::new(true);
    t.step(200);
    for (who, room) in [
        ("owner", &t.alice),
        ("co-host", &t.bob),
        ("guest", &t.carol),
    ] {
        out.push((
            format!("online-{who}"),
            OptionsModel::new(Settings::default(), World::default()).with_room(room.clone()),
        ));
    }
    rooms.push(t);
    out
}

/// The drawings recorded, by a name: what each drew, as a digest; and
/// the boxes each draws as outlines ([`outlines`]).
struct Drawings {
    env: Env,
    lines: Vec<String>,
    outlines: Outlines,
}

impl Drawings {
    fn cx() -> Cx {
        Cx::new(
            false,
            ddi_actor::screen::Viewport::new([1280.0, 720.0], [1280.0, 720.0], 1.0),
            0.0,
            0.0,
            None,
            Rc::default(),
        )
    }

    fn drawn(&mut self, name: &str, actor: &ddi_actor::Actor) {
        let text = rounded(&format!("{actor:?}"));
        self.lines.push(format!("{name}\t{}", digest(&text)));
        outlines(name, actor, &mut self.outlines);
    }

    /// A tile's picture: a drawing drawn, a moving one at two moments, a
    /// still's settings, phrase and what is drawn over it.
    fn picture(&mut self, name: &str, picture: &Picture, size: [f32; 2]) -> String {
        match picture {
            Picture::Drawn(draw) => {
                let a = draw(&self.env, size, &mut Self::cx());
                self.drawn(name, &a);
                "drawn".into()
            }
            Picture::Moving(draw) => {
                for t in [0.0, 0.7] {
                    let a = draw(&self.env, size, t, &mut Self::cx());
                    self.drawn(&format!("{name}@{t}"), &a);
                }
                "moving".into()
            }
            Picture::Still(still) => self.still(name, still, size),
        }
    }

    fn still(&mut self, name: &str, still: &StillPicture, size: [f32; 2]) -> String {
        if let Some(over) = &still.over {
            let a = over(&self.env, size, &mut Self::cx());
            self.drawn(&format!("{name}.over"), &a);
        }
        let settings = serde_json::to_value(&still.settings).expect("settings as JSON");
        format!(
            "still {} {} over {} generated {}",
            digest(&settings.to_string()),
            still
                .subject
                .phrase()
                .map_or("-".to_string(), |p| digest(&rounded(&format!("{p:?}")))),
            still.over.is_some(),
            still.subject.is_generated(),
        )
    }

    /// A chooser of tiles: its frame's words and numbers, each tile's.
    fn spec(&mut self, name: &str, spec: &Spec) -> String {
        let mut tiles = Vec::new();
        for (k, t) in spec.tiles.iter().enumerate() {
            let p = self.picture(&format!("{name}.tile{k}"), &t.picture, spec.picture);
            tiles.push(format!(
                "{}:{} {} | {} | {p}",
                t.group, t.value, t.label, t.note
            ));
        }
        let text = format!(
            "{}|{}|{}|{:?}|{}|{:?}|{}|{:?}|{}",
            spec.title,
            spec.lead,
            spec.legend,
            spec.groups,
            rounded(&format!("{:?}", spec.picture)),
            spec.columns,
            spec.notes,
            spec.live,
            tiles.join("\n"),
        );
        format!(
            "tiles {} columns {} groups {} #{}",
            spec.tiles.len(),
            spec.columns,
            spec.groups.len(),
            digest(&text)
        )
    }

    fn dial(&mut self, name: &str, d: &DialSpec) -> String {
        let picture = match &d.picture {
            DialPicture::None => "none".to_string(),
            DialPicture::Still(make) => {
                self.still(&format!("{name}.still"), &make(d.chosen), d.size)
            }
            DialPicture::Drawn(make) => {
                let moving = make(d.chosen);
                for t in [0.0, 0.7] {
                    let a = moving(&self.env, d.size, t, &mut Self::cx());
                    self.drawn(&format!("{name}@{t}"), &a);
                }
                "drawn".into()
            }
        };
        let sentences: Vec<String> = d
            .sentence
            .as_ref()
            .map(|s| (0..d.values.len()).map(|i| s(i)).collect())
            .unwrap_or_default();
        let text = format!(
            "{}|{}|{}|{:?}|{}|{:?}|{}|{}|{}|{}|{}",
            d.id,
            d.title,
            d.lead,
            d.values,
            d.chosen,
            d.stops,
            d.coarse,
            rounded(&format!("{:?}", d.size)),
            d.live,
            picture,
            sentences.join("|"),
        );
        format!(
            "dial {} chosen {} {picture} #{}",
            d.values.len(),
            d.chosen,
            digest(&text)
        )
    }

    fn card(&mut self, name: &str, card: Option<CardPicture>) -> String {
        match card {
            None => "-".into(),
            Some(CardPicture::Tile(tile, natural)) => {
                let p = self.picture(&format!("{name}.card"), &tile.picture, natural);
                let text = format!(
                    "{}:{} {} {} {p}",
                    tile.group, tile.value, tile.label, tile.note
                );
                format!(
                    "tile {} {} #{}",
                    tile.value,
                    rounded(&format!("{natural:?}")),
                    digest(&text)
                )
            }
            Some(CardPicture::Lane {
                picture,
                natural,
                source,
                crop,
                caps,
            }) => {
                let p = self.picture(&format!("{name}.card"), &picture, natural);
                let caps: Vec<String> = caps.iter().map(|c| c.label()).collect();
                format!(
                    "lane {source} {} {} {p} [{}]",
                    rounded(&format!("{natural:?}")),
                    rounded(&format!("{crop:?}")),
                    caps.join(" ")
                )
            }
            Some(CardPicture::Switch { art, on }) => {
                for side in [false, true] {
                    let Some(draw) = super::options_cards_art::side(art, side) else {
                        continue;
                    };
                    let a = draw(&self.env, [120.0, 120.0], &mut Self::cx());
                    self.drawn(&format!("{name}.card.{side}"), &a);
                }
                format!("switch sides {} on {on}", art.sides)
            }
            Some(CardPicture::Mark(draw)) => {
                let a = draw(&self.env, [66.0, 84.0], &mut Self::cx());
                self.drawn(&format!("{name}.card"), &a);
                "mark".into()
            }
            Some(CardPicture::Control { draw, caps }) => {
                let a = draw(&self.env, [66.0, 84.0], &mut Self::cx());
                self.drawn(&format!("{name}.card"), &a);
                format!("control {}", caps.iter().map(|c| c.label()).collect::<Vec<_>>().join(" "))
            }
            Some(CardPicture::Dial {
                picture,
                value,
                natural,
            }) => {
                let p = match &picture {
                    DialPicture::None => "none".to_string(),
                    DialPicture::Still(make) => {
                        self.still(&format!("{name}.card"), &make(value), natural)
                    }
                    DialPicture::Drawn(make) => {
                        let a = make(value)(&self.env, natural, 0.0, &mut Self::cx());
                        self.drawn(&format!("{name}.card"), &a);
                        "drawn".into()
                    }
                };
                format!("dial {value} {} {p}", rounded(&format!("{natural:?}")))
            }
        }
    }
}

/// Every row's line, and the start prompt's.
fn record() -> (Vec<String>, Drawings) {
    let mut rooms = Vec::new();
    let mut draws = Drawings {
        env: super::test_kit::env(),
        lines: Vec::new(),
        outlines: Outlines::default(),
    };
    let mut out = Vec::new();
    for (name, m) in worlds(&mut rooms) {
        if name.starts_with("full-") {
            crate::state::settings::give_sharing(Some(true));
        } else {
            crate::state::settings::forget_given(crate::state::experimental::Switch::Sharing);
        }
        let model = Rc::new(RefCell::new(m));
        let pictures = super::options_shell::pictures(model.clone());
        for level in [Level::Advanced, Level::Basic] {
            let advanced = level == Level::Advanced;
            let d = model.borrow().data_at(level);
            for s in &d.sections {
                for o in &s.options {
                    let at = format!("{name}\t{level:?}\t{}\t{}", s.id, o.id);
                    // A row's foot, where it has none, left out (round
                    // R4 gave rows the field after the record was
                    // written; only Sharing's Server has one), and its
                    // note's cut, where at its end (round VF, the same).
                    let row = format!("{o:?}").replace("foot: \"\", ", "").replace("note_cut: None, ", "").replace("current: false, ", "");
                    let row = digest(&rounded(&row));
                    if o.also.is_some() {
                        out.push(format!("{at}\talso\t#{row}"));
                        continue;
                    }
                    let m = model.borrow();
                    let (kind, entry, prompt, card) = ddi_l10n::at_level(advanced, || {
                        let kind = kind_name(ch::kind(&m, &o.id));
                        let entry = match ch::entry(&m, &o.id) {
                            None => "-".to_string(),
                            Some(Entry::Tiles(spec)) => draws.spec(&format!("{at}.entry"), &spec),
                            Some(Entry::Dial(d)) => draws.dial(&format!("{at}.entry"), &d),
                        };
                        let prompt = match ch::spec(&m, &o.id) {
                            None => "-".to_string(),
                            Some(spec) => draws.spec(&format!("{at}.prompt"), &spec),
                        };
                        let card = draws.card(&at, pictures(&o.id, &d.sections));
                        (kind, entry, prompt, card)
                    });
                    out.push(format!(
                        "{at}\t{:?}\tlocked {}\t#{row}\t{kind}\t{entry}\tprompt {prompt}\tcard {card}\tmarked {}",
                        o.level,
                        o.locked,
                        d.choosers.contains(&o.id),
                    ));
                }
            }
        }
    }
    out.extend(prompt_lines(&mut draws));
    (out, draws)
}

/// The start prompt's rows, which open a chooser, and each one's.
fn prompt_lines(draws: &mut Drawings) -> Vec<String> {
    let mut out = Vec::new();
    for (name, stored) in [
        ("new", Settings::default()),
        (
            "full",
            super::options_levels::tests::fullest()
                .into_iter()
                .next()
                .expect("a world")
                .settings,
        ),
    ] {
        for level in [Level::Basic, Level::Advanced] {
            for layout in ["dance-single", "pump-single"] {
                for touch in [false, true] {
                    let mut stored = stored.clone();
                    stored.level = level;
                    let mut p =
                        super::prompt_options::PlayOptions::new(stored, layout, Platform::Web);
                    p.set_noteskins(
                        vec![
                            ("dance/Infinito".into(), "Infinito".into()),
                            ("pump/cmd".into(), "cmd".into()),
                        ],
                        true,
                    );
                    p.set_touch(touch);
                    let mut state = super::prompt::PromptState::default();
                    p.show(&mut state);
                    let at = format!("prompt-{name}\t{level:?}\t{layout}\ttouch {touch}");
                    out.push(format!("{at}\tchoosers {:?}", state.option_choosers));
                    for r in p.rows() {
                        let c = match p.chooser(&r.id) {
                            None => "-".to_string(),
                            Some(spec) => draws.spec(&format!("{at}.{}", r.id), &spec),
                        };
                        out.push(format!(
                            "{at}\t{}\t#{}\t{c}",
                            r.id,
                            digest(&rounded(
                                &format!("{r:?}").replace("foot: \"\", ", "").replace("note_cut: None, ", "").replace("current: false, ", "")
                            ))
                        ));
                    }
                }
            }
        }
    }
    out
}

/// Each block of lines (a world at a level: their first two fields) as
/// one line: its name, how many lines and their digest.
fn blocks(what: &str, lines: &[String]) -> Vec<String> {
    let mut out: Vec<(String, usize, String)> = Vec::new();
    for l in lines {
        let key: Vec<&str> = l.splitn(3, '\t').take(2).collect();
        let key = key.join(" ");
        match out.last_mut() {
            Some((k, n, text)) if *k == key => {
                *n += 1;
                text.push_str(l);
                text.push('\n');
            }
            _ => out.push((key, 1, format!("{l}\n"))),
        }
    }
    out.into_iter()
        .map(|(k, n, text)| format!("{what}\t{k}\t{n}\t{}", digest(&text)))
        .collect()
}

#[test]
fn every_row_opens_and_shows_what_it_did() {
    storage::install(Rc::new(MemoryStore::default()));
    let (entries, drawings) = record();
    let drawings = drawings.lines;
    let mut now = blocks("entries", &entries);
    now.extend(blocks("drawings", &drawings));
    if let Ok(dir) = std::env::var("DDI_WRITE_OPTIONS_ENTRIES") {
        let dir = std::path::Path::new(&dir);
        std::fs::write(
            dir.join("options_entries_before.tsv"),
            now.join("\n") + "\n",
        )
        .expect("write");
        std::fs::write(dir.join("entries.tsv"), entries.join("\n") + "\n").expect("write");
        std::fs::write(dir.join("drawings.tsv"), drawings.join("\n") + "\n").expect("write");
        return;
    }
    let before: Vec<&str> = BEFORE.lines().collect();
    let differ: Vec<String> = now
        .iter()
        .filter(|l| !before.contains(&l.as_str()))
        .cloned()
        .collect();
    assert!(
        differ.is_empty() && before.len() == now.len(),
        "blocks changed (write the lines with DDI_WRITE_OPTIONS_ENTRIES and compare):\n{}",
        differ.join("\n")
    );
}

/// The boxes Settings' drawings outline (round DA, item 20): each line a
/// drawing's name and one box, its name, middle, size, thickness,
/// corners' radius and color, as its parent frame has it; and how many
/// were drawn as four bars overlapping at the corners (the helper `ring`
/// that went) rather than as one sprite's own outline.
#[derive(Default)]
struct Outlines {
    lines: Vec<String>,
    bars: usize,
}

/// `actor`'s outlined boxes into `out` (see [`Outlines`]), drawing `name`.
fn outlines(name: &str, actor: &ddi_actor::Actor, out: &mut Outlines) {
    use ddi_actor::{Actor, Kind};
    fn sprite(a: &Actor) -> Option<&ddi_actor::Sprite> {
        match &a.kind {
            Kind::Sprite(s) => Some(s),
            _ => None,
        }
    }
    let line = |box_name: &str, at: [f32; 2], size: [f32; 2], thick: f32, radius: f32, color: [f32; 4]| {
        rounded(&format!("{name}\t{box_name} {at:?} {size:?} {thick:?} r{radius:?} {color:?}"))
    };
    let parts = actor.children();
    let mut i = 0;
    while i < parts.len() {
        let a = &parts[i];
        // Four bars `{N}.T`, `.B`, `.L`, `.R` (the old ring): one box.
        if let Some(stem) = a.name.strip_suffix(".T")
            && i + 3 < parts.len()
            && [".B", ".L", ".R"].iter().enumerate().all(|(k, end)| parts[i + 1 + k].name == format!("{stem}{end}"))
            && let (Some(t), Some(l)) = (sprite(a), sprite(&parts[i + 2]))
        {
            let at = [a.current().pos[0], parts[i + 2].current().pos[1]];
            let size = [t.size[0], l.size[1]];
            out.lines.push(line(stem, at, size, t.size[1], 0.0, a.current().diffuse[0]));
            out.bars += 1;
            i += 4;
            continue;
        }
        if let Some(s) = sprite(a)
            && s.shape.outline > 0.0
        {
            let p = a.current().pos;
            out.lines.push(line(&a.name, [p[0], p[1]], s.size, s.shape.outline, s.shape.radius, a.current().diffuse[0]));
        }
        outlines(name, a, out);
        i += 1;
    }
}

/// Every box Settings' drawings outline, and the home's Battle tile's
/// (its opponents' fields' edges): as [`outlines`] writes them, a line
/// each.
fn every_outline() -> Outlines {
    storage::install(Rc::new(MemoryStore::default()));
    let (_, mut draws) = record();
    let field = |_: Option<usize>, _: [f32; 2], _: &mut Cx| None;
    for size in [[300.0, 170.0], [160.0, 90.0]] {
        let tile = super::options_home_art::battle(&draws.env, size, &field, &mut Drawings::cx());
        draws.drawn(&format!("home.battle {size:?}"), &tile);
    }
    // Repeats' tiles (a room's rule shown only under Song choice: Group).
    for kind in 0..3 {
        let tile = super::options_explained_art::repeats(&draws.env, [320.0, 180.0], kind);
        draws.drawn(&format!("repeats {kind}"), &tile);
    }
    draws.outlines
}

/// Round DA, item 20: every box a drawing outlines is the one it was when
/// it was four bars (`options_cards_art::ring`, gone): the same middle,
/// size, thickness and color, its corners square. The lines' digest was
/// taken from the four bars before they went.
#[test]
fn every_outlined_box_keeps_its_box() {
    let o = every_outline();
    let text = o.lines.join("\n");
    if std::env::var("DDI_PRINT_OUTLINES").is_ok() {
        println!("{text}");
    }
    assert_eq!((o.lines.len(), digest(&text).as_str()), (3375, "4565fc2f2c70e9dc"), "the boxes outlined");
}

/// Round DA, item 20: no drawing outlines a box with four bars that
/// overlap at its corners (a translucent color showed the overlap): every
/// outline is a sprite's own.
#[test]
fn no_drawing_outlines_a_box_with_four_bars() {
    let o = every_outline();
    assert_eq!(o.bars, 0, "boxes outlined with four bars");
}
