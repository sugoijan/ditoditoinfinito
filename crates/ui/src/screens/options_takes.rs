//! An announcer's tag's tiles (round PN, `docs/plans/ui-levels.md`,
//! section 43): what the tag leaves out, shown on the chosen pack's own
//! takes. Of the lines a take carrying the tag is said for, the one with
//! the most takes (`ddi_library::announcer::pool::TagLine`), headed by its
//! name as the announcer studio names it, its takes listed with their
//! words (their files' names read as words), those carrying the tag
//! marked with its name. On, every take listed; Off, those carrying the
//! tag struck out, their place kept. The focused tile says one of its own
//! takes (`super::options_sounds::take_scene`): Off one the tag leaves,
//! On one carrying it. A tag no take of the language spoken carries has
//! no picture: its chooser is its words.

use std::rc::Rc;

use ddi_actor::Actor;
use ddi_l10n::UiText;
use ddi_l10n::msg::options as m;
use ddi_library::announcer::pool::TagLine;

use super::chooser::{Liveness, Picture, Spec, Tile};
use super::data::OptionDef;
use super::options_cards_art::{alpha, piece};
use super::options_choosers::Make;
use super::options_model::{ANNOUNCER_TAG, OptionsModel};
use super::{Env, frame, left};
use crate::look::call;
use crate::screen::Cx;

/// A tile's picture, as large as two side by side allow.
pub const PICTURE: [f32; 2] = [380.0, 280.0];

/// The most takes a picture lists: every one carrying the tag, then the
/// others in the pack's order up to it.
pub const MOST: usize = 6;

/// Tag row `id`'s line, where a take of the pack chosen carries the tag.
pub fn of<'a>(model: &'a OptionsModel, id: &str) -> Option<&'a TagLine> {
    let tag = id.strip_prefix(ANNOUNCER_TAG)?;
    let key = model.settings.announcer.as_ref()?;
    model
        .world
        .announcer_offers
        .get(key)?
        .tagged
        .iter()
        .find(|t| t.tag == tag)
}

/// The tag's name as the pack gives it (data).
fn label(model: &OptionsModel, id: &str) -> String {
    let tag = id.strip_prefix(ANNOUNCER_TAG).unwrap_or(id);
    model
        .settings
        .announcer
        .as_ref()
        .and_then(|k| model.world.announcer_offers.get(k))
        .and_then(|o| o.tags.iter().find(|t| t.name == tag))
        .map_or_else(|| tag.to_string(), |t| t.label.clone())
}

/// The takes a picture lists ([`MOST`]): their words and whether they
/// carry the tag, in the pack's order.
pub fn listed(line: &TagLine) -> Vec<(String, bool)> {
    let tagged = line.takes.iter().filter(|t| t.tagged).count();
    let mut room = MOST.saturating_sub(tagged);
    line.takes
        .iter()
        .filter(|t| {
            t.tagged
                || (room > 0 && {
                    room -= 1;
                    true
                })
        })
        .take(MOST)
        .map(|t| (t.words.clone(), t.tagged))
        .collect()
}

/// The take tag row `id`'s tile for `on` says: Off the first the tag
/// leaves, On the first carrying it (a path of the pack's files).
pub fn take_said(model: &OptionsModel, id: &str, on: bool) -> Option<String> {
    let line = of(model, id)?;
    line.takes
        .iter()
        .find(|t| t.tagged == on)
        .map(|t| t.file.as_str().to_string())
}

/// What side `on` means, under its tile: Profanity's own lines, else the
/// tag's.
fn side_line(model: &OptionsModel, id: &str, on: bool) -> String {
    if let Some(art) = super::options_choosers::switch_art(model, id) {
        return art.line(on);
    }
    if on {
        m::takes_on().into()
    } else {
        m::takes_off(label(model, id)).into()
    }
}

/// Tag row `id`'s chooser: its Off and On tiles, each its takes.
pub fn spec(model: &OptionsModel, id: &str, row: &OptionDef, make: Make) -> Option<Spec> {
    let line = of(model, id)?;
    if row.values().len() != 2 {
        return None;
    }
    let tiles = (0..2)
        .filter(|&i| make.wants(row, i))
        .map(|i| {
            Tile::of(
                row,
                i,
                side_line(model, id, i == 1),
                picture(model, id, line, i == 1),
            )
        })
        .collect();
    Some(Spec {
        live: Liveness::Stills,
        ..Spec::of_row(row, tiles, PICTURE, 2)
    })
}

/// The picture of `line`'s takes for side `on`.
fn picture(model: &OptionsModel, id: &str, line: &TagLine, on: bool) -> Picture {
    let heading: String = super::studio::name(line.line).into();
    let tag = label(model, id);
    let takes = listed(line);
    Picture::Drawn(Rc::new(move |env, size, cx| {
        draw(env, size, &heading, &tag, &takes, on, cx)
    }))
}

/// The list drawn at [`PICTURE`]'s size, then fitted to `size`.
fn draw(
    env: &Env,
    [w, h]: [f32; 2],
    heading: &str,
    tag: &str,
    takes: &[(String, bool)],
    on: bool,
    _cx: &mut Cx,
) -> Actor {
    let [nw, nh] = PICTURE;
    let pad = 18.0;
    let x0 = -nw / 2.0 + pad;
    let row_h = ((nh - 2.0 * pad - 30.0) / takes.len().max(4) as f32).min(40.0);
    // The heading and the list, centered upright.
    let top = -(30.0 + row_h * takes.len() as f32) / 2.0;
    let mut c = Vec::new();
    c.push(left(
        env.text("Heading", &UiText::data(heading), 14.0, 600, "Secondary"),
        x0,
        top + 8.0,
    ));
    let first = top + 30.0;
    let size = (row_h * 0.42).min(16.0);
    let pill = crate::look::mono_width(tag, size * 0.75) + 14.0;
    for (k, (words, tagged)) in takes.iter().enumerate() {
        let y = first + row_h * (k as f32 + 0.5);
        let out = *tagged && !on;
        let fade = if out { 0.35 } else { 1.0 };
        let mut row = vec![piece(
            "Plate",
            [nw - 2.0 * pad, row_h - 6.0],
            [0.0, y],
            env.color("Plate2"),
            8.0,
        )];
        // A mark where a line of speech starts.
        row.push(piece(
            "Mark",
            [3.0, row_h * 0.4],
            [x0 + 8.0, y],
            env.color(if *tagged { "Danger" } else { "Accent" }),
            1.5,
        ));
        let room = nw - 2.0 * pad - 26.0 - if *tagged { pill + 8.0 } else { 0.0 };
        let mut t = env.text("Words", &UiText::data(words), size, 400, "Text");
        call(&mut t, "maxwidth", &[room]);
        row.push(left(t, x0 + 18.0, y));
        if *tagged {
            let px = nw / 2.0 - pad - 8.0 - pill / 2.0;
            row.push(piece(
                "Tag",
                [pill, size * 1.35],
                [px, y],
                alpha(env.color("Danger"), 0.22),
                size * 0.6,
            ));
            let mut l = env.text("TagName", &UiText::data(tag), size * 0.75, 600, "Danger");
            call(&mut l, "xy", &[px, y]);
            row.push(l);
        }
        let mut row = frame(&format!("Take{k}"), row);
        row.base_alpha = fade;
        c.push(row);
        if out {
            // Struck out: a line through its words, its place kept.
            let len = crate::look::mono_width(words, size).min(room);
            c.push(piece(
                &format!("Struck{k}"),
                [len + 8.0, 2.0],
                [x0 + 14.0 + len / 2.0, y],
                env.color("Danger"),
                1.0,
            ));
        }
    }
    let k = (w / nw).min(h / nh);
    let mut f = frame(if on { "TakesOn" } else { "TakesOff" }, c);
    call(&mut f, "zoom", &[k]);
    f
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screens::options_model::World;
    use crate::state::settings::Settings;
    use ddi_library::announcer::Kept;

    /// The gallery's own pack's shape: a results line of five takes, one
    /// carrying Profanity, and a ready line of one.
    pub(crate) fn kept() -> Kept {
        let mut kept = Kept {
            name: "Mine".into(),
            script: Some(
                "local p = Announcer.pack() \
                 for _, f in ipairs(Announcer.files()) do \
                   if f == 'evaluation f/Damn, that sucks!.ogg' then \
                     p:take(f, { tags = { 'profanity' } }) else p:take(f) end \
                 end \
                 p:tag('profanity', { label = 'Profanity', default = false }) return p"
                    .into(),
            ),
            ..Kept::default()
        };
        kept.lines
            .insert("gameplay ready".into(), vec!["gameplay ready/a.ogg".into()]);
        kept.lines.insert(
            "evaluation f".into(),
            vec![
                "evaluation f/Damn, that sucks!.ogg".into(),
                "evaluation f/Keep at it.ogg".into(),
                "evaluation f/So close.ogg".into(),
                "evaluation f/Try that one again.ogg".into(),
            ],
        );
        kept
    }

    fn model(kept: &Kept) -> OptionsModel {
        let mut m = OptionsModel::new(
            Settings {
                announcer: Some(kept.key()),
                ..Settings::default()
            },
            World::default(),
        );
        m.set_announcers_kept(std::slice::from_ref(kept), true);
        m
    }

    /// Round PN: Profanity's tiles list the pack's own takes of its line
    /// with the most takes, headed by its name; the tagged take marked,
    /// struck out on Off, still listed; the focused tile says one of its
    /// own takes; a tag no take carries has words alone.
    #[test]
    fn a_tags_tiles_list_the_packs_own_takes() {
        let kept = kept();
        let m = model(&kept);
        let id = "announcer.tag.profanity";
        let line = of(&m, id).expect("a line");
        assert_eq!(
            String::from(super::super::studio::name(line.line)),
            String::from(super::super::studio::name(
                ddi_library::announcer::Line::Grade(ddi_library::announcer::Grade::F)
            ))
        );
        assert_eq!(
            listed(line),
            [
                ("Damn, that sucks!".to_string(), true),
                ("Keep at it".to_string(), false),
                ("So close".to_string(), false),
                ("Try that one again".to_string(), false),
            ]
        );
        let spec = super::super::options_choosers::entry(&m, id);
        let Some(super::super::options_choosers::Entry::Tiles(spec)) = spec else {
            panic!("no tiles")
        };
        assert_eq!(spec.picture, PICTURE);
        assert_eq!(spec.tiles.len(), 2);
        assert!(
            spec.tiles
                .iter()
                .all(|t| matches!(t.picture, Picture::Drawn(_)))
        );
        assert_eq!(
            take_said(&m, id, false).as_deref(),
            Some("evaluation f/Keep at it.ogg")
        );
        assert_eq!(
            take_said(&m, id, true).as_deref(),
            Some("evaluation f/Damn, that sucks!.ogg")
        );
        let off = super::super::options_sounds::scene_for(&m, id, 0).expect("a scene");
        assert_eq!(off.take.as_deref(), Some("evaluation f/Keep at it.ogg"));
        let on = super::super::options_sounds::scene_for(&m, id, 1).expect("a scene");
        assert_eq!(
            on.take.as_deref(),
            Some("evaluation f/Damn, that sucks!.ogg")
        );
        // A tag no take carries: no picture, its words.
        let mut bare = kept.clone();
        bare.script = Some(
            "local p = Announcer.pack() for _, f in ipairs(Announcer.files()) do p:take(f) end \
             p:tag('profanity', { label = 'Profanity', default = false }) return p"
                .into(),
        );
        let m = model(&bare);
        assert!(of(&m, id).is_none());
        assert_eq!(super::super::options_choosers::kind(&m, id), None);
        let Some(super::super::options_choosers::Entry::Tiles(words)) =
            super::super::options_choosers::entry(&m, id)
        else {
            panic!("no words")
        };
        assert!(
            words
                .tiles
                .iter()
                .all(|t| !matches!(&t.picture, Picture::Still(_)))
        );
        assert!(super::super::options_sounds::scene_for(&m, id, 1).is_none());
    }
}
