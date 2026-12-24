//! Every text the screens show passes through `ddi_l10n`
//! (plan `localization`). In the pseudo-language `qps-ploc` a
//! message reads «…» and data ‹…›; any other text with a letter in it is
//! written in code, and fails (make it a message, in every language), as
//! does a run joining two messages into a sentence (JOINED). Each run of
//! digits reads `#` in the failure.
//!
//! Walked: the start menu, song select, the start prompt at each step
//! but a card (whose lines are its caller's), the results,
//! Options' rows and confirmations, the play history, the credits, calibration's menu, the
//! folders offer, the import and manage dialogs, the number forms, the
//! announcer studio and its scenes' frame, the chart editor with its
//! menus and dialogs, on both shells' wording and in both layouts.

use std::collections::BTreeSet;
use std::rc::Rc;

use ddi_platform::storage::{self, MemoryStore};

use super::calibration::{RunEnd, run_line};
use super::credits;
use super::data::{PackEntry, Platform};
use super::folders_offer::FoldersOfferDialog;
use super::numbers::{Format as NumberFormat, Number, NumberDialog, Numbers};
use super::options_model::{OptionsModel, Reset, Sample, World};
use super::page::Block;
use super::prompt::PromptStep;
use super::select_dialogs::{ImportDialog, Manage, ManageDialog};
use super::test_kit::{env, harness};
use super::{COMPACT, DESIGN, Env, sample};
use crate::message::{Message, Param};
use crate::state::settings::{Level, Settings};
use crate::testing::Harness;
use crate::{Modifiers, PointerKind, TextMode};

/// Sets the hidden option that opens a room's Rules by themselves on
/// entering (`Settings::multiplayer_rules_first`), so the walk shows
/// their first form too.
fn rules_first(on: bool) {
    let mut settings = crate::state::settings::Settings::load();
    settings.multiplayer_rules_first = on;
    settings.save();
}

/// What of `text` is neither a message nor data: what stands outside
/// every «…» and ‹…› run. `inside`: the text begins inside a message
/// wrapped from the runs before it ([`still_open`]), so what comes
/// before its closing » is the message's. A message or data cut to fit
/// (opened, never closed: a name in a narrow column) is one to its end.
fn outside(inside: bool, text: &str) -> String {
    outside_at(usize::from(inside), text)
}

/// [`outside`] for a text that begins `depth` messages deep (a message
/// holding others in its variables, wrapped over several runs).
fn outside_at(depth: usize, text: &str) -> String {
    let mut depth = depth;
    let mut data = false;
    let mut left = String::new();
    for c in text.chars() {
        match c {
            '«' => depth += 1,
            '»' if depth > 0 => depth -= 1,
            // A message closing that these runs never saw open (runs not
            // drawn in order): what came before it was its text.
            '»' => left.clear(),
            '‹' if depth == 0 => data = true,
            '›' if depth == 0 => data = false,
            c if depth == 0 && !data => left.push(c),
            _ => {}
        }
    }
    left
}

/// Text written in code: with a letter in it that is no part of a
/// message nor of data (numbers and signs are no one's language). So a
/// text put together in code from a message and anything else
/// ("«Watching» Bob", "Stage 3: «Ready»") is reported as well as one
/// with no message at all: a sentence is one message, with what it
/// names in its variables.
fn in_code(text: &str) -> bool {
    in_code_within(false, text)
}

/// [`in_code`] for the next of the runs drawn in order, `inside` a
/// message wrapped from the runs before it or not.
fn in_code_within(inside: bool, text: &str) -> bool {
    outside(inside, text).chars().any(char::is_alphabetic)
}

/// Review tests-3: the checker passed any text that began with « or
/// ended with », so a message with code text beside it was never
/// reported.
#[test]
fn text_beside_a_message_is_text_written_in_code() {
    assert!(in_code("«Watching» Bob"));
    assert!(in_code("Stage 3: «Ready»"));
    assert!(in_code("«a» · and · «b»"));
    assert!(in_code("Plain"));
    // Messages, data, lists of tags, numbers and signs alone are fine.
    assert!(!in_code("«Watching ‹Bob›»"));
    assert!(!in_code("«Hard» 13"));
    assert!(!in_code("×2 · «reverse» · «mirror»"));
    assert!(!in_code("‹Hard 13› · «Single» · «AUTOPLAY»"));
    assert!(!in_code("‹A name cut to fi…"));
    assert!(!in_code("«A message cut to fi…"));
    assert!(!in_code("12:34 / 56%"));
    // A wrapped message's lines are the message's, to its closing mark.
    assert!(!in_code("«Šóɱé ļóñĝ"));
    assert!(!in_code_within(true, "ţéхţ ŵŕáppéď"));
    assert!(!in_code_within(true, "ó'éŕ ļíñéš~~»"));
    assert!(in_code_within(true, "ó'éŕ ļíñéš~~» then code"));
    assert!(!in_code("ó'éŕ ļíñéš~~»"));
}

/// The list's form of a text: one line, each run of digits `#` (the
/// offsets' hundred values are one text).
fn line(text: &str) -> String {
    let mut out = String::new();
    let mut digits = false;
    for c in text.trim().chars() {
        match c {
            '0'..='9' if digits => {}
            '0'..='9' => {
                digits = true;
                out.push('#');
            }
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c => out.push(c),
        }
        if !c.is_ascii_digit() {
            digits = false;
        }
    }
    out
}

/// A run joining two messages: a sentence built in code, which another
/// language cannot reorder or agree. A list of tags (the mods line's
/// "×2 · «reverse» · «mirror»", a chart's "Hard 13 · «Single»") is fine:
/// messages with " · " alone between them. A message holding others in
/// its variables (a lane's name in "«KeyF moved from «Down» to «Left».»")
/// is one message: its translation places them.
fn joined(text: &str) -> bool {
    joined_at(0, text)
}

/// [`joined`] for a text that begins `depth` messages deep: what stands
/// between two messages inside another is that message's.
fn joined_at(depth: usize, text: &str) -> bool {
    let mut depth = depth;
    // What stands since the last whole message, once there was one.
    let mut between: Option<String> = None;
    for c in text.chars() {
        match c {
            '«' => {
                if depth == 0 && between.as_deref().is_some_and(|b| !list_separated(b)) {
                    return true;
                }
                depth += 1;
            }
            '»' if depth > 0 => {
                depth -= 1;
                if depth == 0 {
                    between = Some(String::new());
                }
            }
            c if depth == 0 => {
                if let Some(b) = &mut between {
                    b.push(c);
                }
            }
            _ => {}
        }
    }
    false
}

/// What may stand between two messages of a list of tags: " · ", data
/// between two such (a speed, a count), never words.
fn list_separated(between: &str) -> bool {
    between.split(" · ").count() > 1
        && between.split(" · ").all(|part| {
            part.is_empty() || !part.chars().any(char::is_alphabetic) || part.starts_with('‹')
        })
}

#[test]
fn a_list_of_tags_is_not_a_sentence() {
    assert!(!joined("«Hard» 13"));
    assert!(!joined("×2 · «reverse» · «mirror»"));
    assert!(!joined("‹Hard 13› · «Single» · «AUTOPLAY»"));
    assert!(!joined("«a» · 3 · «b»"));
    assert!(joined("«Off» «On»"));
    assert!(joined("«Remove» the pack «Songs»?"));
    assert!(joined("«a» · and · «b»"));
    // Messages in a message's variables.
    assert!(!joined("«KeyF moved from «Down~» to «Left~».~~»"));
    assert!(!joined("«‹KeyF› «Down» · «Left»» · «b»"));
    assert!(joined("«a «x» b» «c»"));
}

/// Whether a message is still open after `text`, the next of the runs
/// drawn in order: a message wrapped over several runs (a dialog's text,
/// a line each) opens with « on its first and closes with » on its last;
/// the lines between have neither.
fn still_open(open: bool, text: &str) -> bool {
    match (text.rfind('«'), text.rfind('»')) {
        (Some(a), Some(b)) => a > b,
        (Some(_), None) => true,
        (None, Some(_)) => false,
        (None, None) => open,
    }
}

#[test]
fn a_wrapped_message_s_lines_are_the_message_s() {
    let lines = ["«Šóɱé ļóñĝ", "ţéхţ ŵŕáppéď", "ó'éŕ ļíñéš~~»", "Then code"];
    let mut open = false;
    let inside: Vec<bool> = lines
        .iter()
        .map(|t| {
            let was = open;
            open = still_open(open, t);
            was
        })
        .collect();
    assert_eq!(inside, [false, true, true, false]);
    assert!(!still_open(false, "«a» and «b»"));
    assert!(still_open(false, "‹data› · «a long"));
}

/// The texts of a page's blocks, folds unfolded; not a field's value
/// (what the player typed).
fn doc_texts(blocks: &[Block], out: &mut Vec<String>) {
    for b in blocks {
        match b {
            Block::Heading(s)
            | Block::Subheading(s)
            | Block::Text(s)
            | Block::Muted(s)
            | Block::Mono(s)
            | Block::Note(s) => out.push(s.clone()),
            Block::Link { label, .. }
            | Block::Button { label, .. }
            | Block::Action { label, .. } => out.push(label.clone()),
            Block::Fold { label, body, .. } => {
                out.push(label.clone());
                doc_texts(body, out);
            }
            Block::Zone { .. } | Block::Columns { .. } => {
                for inner in b.inner() {
                    doc_texts(std::slice::from_ref(inner), out);
                }
            }
            Block::Actions(actions) => out.extend(actions.iter().map(|a| a.label.clone())),
            Block::Field { label, hint, .. } => out.extend([label.clone(), hint.clone()]),
            Block::Entry {
                text,
                detail,
                actions,
            } => {
                out.push(text.clone());
                out.extend(detail.clone());
                out.extend(actions.iter().map(|a| a.label.clone()));
            }
            // The code is data; its plate's words are ours.
            Block::Code { copied, .. } => {
                out.push(super::code_plate::words(*copied).into());
            }
            Block::Gap => {}
        }
    }
}

/// Every text the announcer studio shows but its page's own chrome:
/// the page in each state of the sample (folds unfolded), the line
/// picker, each line's name and moment, what it says after a scene, the
/// scenes' captions.
fn studio_texts() -> Vec<String> {
    use super::stage::{Caption, CheerAlso};
    use super::studio::{self, View};
    use ddi_library::announcer::draft::Draft;
    use ddi_library::announcer::{Comment, Line};
    let (draft, view, examples) = sample::studio();
    let mut out = Vec::new();
    let mut other = draft.clone();
    other.tidy = false;
    other.stepmania = true;
    for (d, v, platform) in [
        (&draft, view.clone(), Platform::Web),
        (&other, View::default(), Platform::Web),
        (
            &draft,
            View {
                ready: None,
                ..view.clone()
            },
            Platform::Web,
        ),
        (&draft, view.clone(), Platform::Desktop),
    ] {
        doc_texts(&studio::doc(d, &v, &examples, platform).blocks, &mut out);
    }
    // A pack whose script changes its lines' classes and senses, its
    // takes' too, with each warning (round S7b), the details off and on.
    let (marked, view, examples) = sample::studio_marked();
    for details in [false, true] {
        let v = View {
            details,
            ..view.clone()
        };
        doc_texts(&studio::doc(&marked, &v, &examples, Platform::Desktop).blocks, &mut out);
    }
    for t in &draft.takes {
        let p = studio::picker(&draft, t.id).expect("a take");
        out.push(p.title.into());
        out.extend(p.items.into_iter().map(|(_, label)| label));
        out.push(p.note.into());
    }
    // The dialogs of languages, tags and lines said too, what an import
    // could not carry over, what a tag switched off silences, and the
    // reader's refusal.
    {
        use ddi_library::announcer::draft::{Lost, Silenced};
        let env = super::test_kit::env();
        let take = draft.takes[0].id;
        for d in [&Draft::default(), &draft] {
            let p = studio::language_dialog(env.clone(), d, std::rc::Rc::new(|_, _| true));
            out.extend(p.items().iter().map(|(_, l)| l.clone()));
        }
        let p = studio::tags_dialog(
            env.clone(),
            &draft,
            take,
            false,
            std::rc::Rc::new(|_, _| {}),
        )
        .expect("a take");
        out.extend(p.items().iter().map(|(_, l)| l.clone()));
        // With the details on (round S8): each line's class and sense
        // chosen in their dialogs, a take's sense in its Tags dialog,
        // every choice chosen and not, of lines whose moments differ.
        {
            use ddi_library::announcer::kinds::{Class, Sense};
            let (mut marked, _, _) = sample::studio_marked();
            let lines = [
                Line::Ready,
                Line::ComboStopped,
                Line::Combo(100),
                Line::CommentGood,
                Line::LifeLost,
                Line::Cleared,
            ];
            for _ in 0..2 {
                for line in lines {
                    let c = studio::class_dialog(
                        env.clone(),
                        &marked,
                        line,
                        std::rc::Rc::new(|_, _| {}),
                    )
                    .expect("a moment");
                    out.extend(c.items().iter().map(|(_, l)| l.clone()));
                    let s = studio::sense_dialog(
                        env.clone(),
                        &marked,
                        line,
                        std::rc::Rc::new(|_, _| {}),
                    )
                    .expect("a moment");
                    out.extend(s.items().iter().map(|(_, l)| l.clone()));
                }
                let takes: Vec<u64> = marked.takes.iter().map(|t| t.id).collect();
                for t in takes {
                    let p = studio::tags_dialog(
                        env.clone(),
                        &marked,
                        t,
                        true,
                        std::rc::Rc::new(|_, _| {}),
                    )
                    .expect("a take");
                    out.extend(p.items().iter().map(|(_, l)| l.clone()));
                }
                // Then every other choice made.
                for line in lines {
                    marked.set_line_class(line, Some(Class::Remark));
                    marked.set_line_class(line, Some(Class::Outcome));
                    marked.set_line_sense(line, Some(Sense::Neutral));
                }
                let takes: Vec<u64> = marked.takes.iter().map(|t| t.id).collect();
                for t in takes {
                    marked.set_take_sense(t, Some(Sense::BadNews));
                }
            }
            let v = View {
                details: true,
                ..View::default()
            };
            doc_texts(
                &studio::doc(&marked, &v, &examples, Platform::Desktop).blocks,
                &mut out,
            );
            for class in ["opening", "urgent", "outcome", "event", "remark"] {
                out.push(ddi_l10n::msg::studio::class_note(class).into());
            }
            for sense in ["praise", "bad_news", "neutral"] {
                out.push(ddi_l10n::msg::studio::sense_note(sense).into());
            }
            for line in lines {
                out.push(ddi_l10n::msg::studio::class_title(studio::name(line)).into());
                out.push(ddi_l10n::msg::studio::sense_title(studio::name(line)).into());
            }
            for class in ["moment", "urgent", "outcome", "event", "remark"] {
                out.push(ddi_l10n::msg::studio::choose_class(class).into());
                out.push(ddi_l10n::msg::studio::class_choice(class).into());
                out.push(ddi_l10n::msg::studio::class_choice_chosen(class).into());
            }
            for sense in ["moment", "praise", "bad_news", "neutral"] {
                out.push(ddi_l10n::msg::studio::choose_sense(sense).into());
                out.push(ddi_l10n::msg::studio::sense_choice(sense).into());
                out.push(ddi_l10n::msg::studio::sense_choice_chosen(sense).into());
            }
            for sense in ["line", "praise", "bad_news", "neutral"] {
                out.push(ddi_l10n::msg::studio::take_sense_choice(sense).into());
                out.push(ddi_l10n::msg::studio::take_sense_choice_chosen(sense).into());
            }
        }
        let p = studio::also_picker(env.clone(), &draft, take, std::rc::Rc::new(|_, _, _| {}))
            .expect("a take");
        out.extend(p.items().iter().map(|(_, l)| l.clone()));
        let m = || ddi_l10n::msg::studio::status_unread(ddi_l10n::UiText::data("a.ogg"));
        out.push(m().into());
        for t in [
            ddi_l10n::msg::studio::language_title_name(),
            ddi_l10n::msg::studio::language_note_name(),
            ddi_l10n::msg::studio::language_title_add(),
            ddi_l10n::msg::studio::language_note_add(),
            ddi_l10n::msg::studio::tags_title("a.ogg"),
            ddi_l10n::msg::studio::tags_note(),
            ddi_l10n::msg::studio::tag_new_title(),
            ddi_l10n::msg::studio::tag_new_note(),
            ddi_l10n::msg::studio::tag_not_a_word(),
            ddi_l10n::msg::studio::also_title(),
            ddi_l10n::msg::studio::also_note("a.ogg"),
        ] {
            out.push(t.into());
        }
        for l in [
            Lost::Refused("no".into()),
            Lost::Script,
            Lost::Settings(vec!["Mood".into()]),
            Lost::ByGameLanguage,
            Lost::Weights,
            Lost::EveryLanguage(1, "en".into()),
            Lost::EveryLanguage(3, "ja".into()),
            Lost::TwoLanguages(2),
            Lost::Marks(1),
            Lost::Marks(2),
        ] {
            out.push(studio::lost_text(&l).into());
        }
        // Round FD: a recording a pack took twice for a line, each way the
        // two may differ.
        for (tags, when, sense) in [
            (true, false, false),
            (false, true, false),
            (false, false, true),
            (true, true, false),
            (true, false, true),
            (false, true, true),
            (true, true, true),
        ] {
            let t = ddi_library::announcer::pool::Twice {
                file: "en/gameplay ready/ready.ogg".into(),
                line: Line::Ready,
                tags,
                when,
                sense,
            };
            out.push(studio::twice_text(&t).into());
        }
        let mut tagged = draft.clone();
        let restart = tagged.add("gameplay restart.mp3", 1, b"ID3");
        tagged.toggle_tag(restart, "calm");
        let battle = tagged.add("battle stage won.mp3", 1, b"ID3");
        tagged.toggle_tag(battle, "calm");
        for lang in [None, Some("en".to_string())] {
            for (line, instead) in [
                (Line::Restart, Some(Line::Ready)),
                (Line::Restart, None),
                (Line::Battle(ddi_library::announcer::Battle::StageWon), None),
            ] {
                let s = Silenced {
                    line,
                    lang: lang.clone(),
                    instead,
                };
                out.push(studio::silenced_text(&s).into());
            }
        }
    }
    let empty = Draft::default();
    // A pack's own counts too, and what the combo dialog says.
    out.push(ddi_l10n::msg::studio::combo_not_a_count().into());
    out.push(ddi_l10n::msg::studio::combo_listed(64).into());
    for line in Line::all()
        .into_iter()
        .chain([64, 1024, 1500].map(Line::Combo))
    {
        out.push(studio::name(line).into());
        out.push(studio::when(line).into());
        out.push(studio::without(line, &empty).into());
        out.push(studio::without(line, &draft).into());
        // Two lines heard are one message with two names in it, which
        // the walk cannot tell from two messages put together.
        out.push(studio::heard(line, &[line], None).into());
        out.push(studio::heard(line, &[line], Some("Mr. Clank")).into());
        out.push(studio::heard(line, &[], None).into());
    }
    for c in [
        Caption::Start,
        Caption::SongSelect,
        Caption::Chosen(Comment::New),
        Caption::Chosen(Comment::Hard),
        Caption::Chosen(Comment::Repeat),
        Caption::Chosen(Comment::General),
        Caption::Chosen(Comment::Chasing),
        Caption::Chosen(Comment::Favorite),
        Caption::Chosen(Comment::Stretch),
        Caption::Chosen(Comment::Comfortable),
        Caption::Quit,
        Caption::FirstClear,
        Caption::NewRecord {
            score: "92.40%".into(),
        },
        Caption::FullCombo {
            judgment: "Fantastic".into(),
            best: true,
        },
        Caption::FullCombo {
            judgment: "Excellent".into(),
            best: false,
        },
        Caption::Failed,
        Caption::Graded { grade: "S".into() },
        Caption::Cheer {
            grade: "AA".into(),
            also: CheerAlso::Nothing,
        },
        Caption::Cheer {
            grade: "AA".into(),
            also: CheerAlso::NewRecord,
        },
        Caption::Cheer {
            grade: "AA".into(),
            also: CheerAlso::FirstClear,
        },
    ] {
        out.push(c.text().into());
    }
    out
}

/// The frame a studio's scene is shown in, over the start menu, a line's
/// words said over it.
fn stage_frame(h: &mut Harness, env: &Env, words: ddi_l10n::UiText) {
    use super::stage::{Caption, SAY, StageFrame};
    use crate::message::{Message, Param};
    use ddi_l10n::msg::studio as ms;
    use ddi_library::announcer::{Comment, Line};
    h.push(sample::start_screen(env, false));
    let line = Line::SelectMusic(Comment::Hard);
    h.ui.push_chrome(StageFrame::new(
        env.clone(),
        &super::studio::name(line),
        &ms::stage_voice_example("Mr. Clank"),
        &Caption::Chosen(Comment::Hard).text(),
        Rc::new(|_| {}),
    ));
    h.run(0.5);
    h.ui.broadcast(
        Message::new(SAY)
            .with("Text", Param::Str(words.into()))
            .with("Seconds", Param::Num(2.0)),
    );
}

fn shown(h: &mut Harness, found: &mut BTreeSet<String>) {
    h.run(0.5);
    checked(h.texts(), found);
}

/// [`shown`]'s check of texts drawn in order (or each whole, unwrapped).
fn checked(texts: Vec<String>, found: &mut BTreeSet<String>) {
    let mut depth = 0;
    for t in texts {
        // A line inside a wrapped message is the message's (as deep as
        // the messages around it, one holding others in its variables).
        let at = depth;
        depth = depth_after(depth, &t);
        if outside_at(at, &t).chars().any(char::is_alphabetic) {
            found.insert(line(&t));
        }
        if joined_at(at, &t) {
            found.insert(format!("JOINED {}", line(&t)));
        }
    }
}

/// How many messages are open after `text`, the next of the runs drawn
/// in order, `depth` open before it: a message wrapped over several runs
/// opens with « on one and closes with » on a later one; a » that closes
/// nothing seen (runs not drawn in order) closes what was open.
fn depth_after(depth: usize, text: &str) -> usize {
    text.chars().fold(depth, |d, c| match c {
        '«' => d + 1,
        '»' => d.saturating_sub(1),
        _ => d,
    })
}

#[test]
fn a_message_holding_others_may_wrap_between_them() {
    let lines = [
        "«Version 1, from ‹Tests›. What it does: «searching» · «fetching». «Its",
        "songs can be played here.» «Its page: ‹x›.» SHA-256 of its program:",
        "‹ab›~~»",
        "Then code",
    ];
    let mut depth = 0;
    let mut flagged = Vec::new();
    for l in lines {
        let at = depth;
        depth = depth_after(depth, l);
        flagged.push(
            outside_at(at, l).chars().any(char::is_alphabetic) || joined_at(at, l),
        );
    }
    assert_eq!(flagged, [false, false, false, true]);
    assert_eq!(depth_after(0, "«a» and «b"), 1);
    assert_eq!(depth_after(2, "x»» y"), 0);
}

/// Song select's states beyond its first (typing a search, what it
/// found, a share's songs) and its dialogs in each of their steps.
fn select_walk(env: &Env, harness: &dyn Fn() -> Harness, found: &mut BTreeSet<String>) {
    use super::data::{
        ImportReportView, ImportView, Notice, PlayRow, ShareState, ShareView, SharedView,
    };
    use super::select_dialogs::{NoticesDialog, PlaysDialog, ShareDialog, VolumeDialog};
    use crate::PointerKind;
    use ddi_library::report::{ImportFailure, ImportReport};
    use std::cell::RefCell;
    // The skill radar's side (round Z1): a rated chart's radar and lines,
    // one waiting for its rating, one never rated (Double: not four
    // lanes).
    {
        use crate::state::ratings;
        ratings::set_mode(crate::state::ratings::Source::Msd);
        let mut data = sample::select();
        let song = &mut data.songs[0];
        for c in &mut song.charts {
            c.digest = Some(ddi_chart::ChartDigest(0x2100 + c.index as u128));
        }
        let rated = song.charts.iter().filter(|c| c.style == "dance-single").count();
        for c in song.charts.iter().filter(|c| c.style == "dance-single").take(rated.saturating_sub(1)) {
            ratings::remember(c.digest.unwrap(), [20.0, 19.0, 12.0, 8.0, 17.0, 6.0, 5.0, 14.0]);
        }
        let id = song.id.clone();
        let play: super::select::PlayFn = Rc::new(|_, _, _, _| {});
        let open: super::select::OpenFn = Rc::new(|_, _| {});
        let mut h = harness();
        h.push(super::select::SelectScreen::new(env.clone(), data, Some(&id), play, open));
        shown(&mut h, found);
        for _ in 0..6 {
            h.key("ArrowDown", "ArrowDown");
            h.run(0.05);
            h.key("ArrowDown", "ArrowDown");
            shown(&mut h, found);
        }
        h.key("Tab", "Tab");
        shown(&mut h, found);
        ratings::set_mode(crate::state::ratings::Source::Song);
    }
    // Typing a search, then what it found.
    let mut h = harness();
    h.push(sample::select_screen(env, None));
    h.run(0.3);
    h.key("Slash", "/");
    shown(&mut h, found);
    h.sync("dream", [5, 5], None);
    h.run(0.2);
    h.key("Escape", "Escape");
    h.key("Escape", "Escape");
    shown(&mut h, found);
    // A share's songs.
    let mut data = sample::select();
    data.shared = Some(SharedView {
        pack: "Pack".into(),
        expires: Some("…".into()),
        ..Default::default()
    });
    let play: super::select::PlayFn = Rc::new(|_, _, _, _| {});
    let open: super::select::OpenFn = Rc::new(|_, _| {});
    let mut h = harness();
    h.push(super::select::SelectScreen::new(
        env.clone(),
        data,
        Some("some-things-must"),
        play,
        open,
    ));
    shown(&mut h, found);
    for platform in [Platform::Web, Platform::Desktop] {
        let mut env = env.clone();
        env.platform = platform;
        // Removing (hiding) a pack, a song: confirmed.
        let pack = PackEntry {
            name: Some("Pack".into()),
            removable: true,
            rereadable: false,
            banner: None,
        };
        for (what, button) in [
            (
                Manage::Pack {
                    pack: pack.clone(),
                    songs: 1,
                },
                "RemovePack",
            ),
            (
                Manage::Song {
                    id: "s".into(),
                    title: "Song".into(),
                    pack: pack.clone(),
                    songs: 1,
                },
                "RemoveSong",
            ),
        ] {
            let mut h = harness();
            h.push(ManageDialog::new(env.clone(), what.clone(), None, false));
            shown(&mut h, found);
            h.tap(PointerKind::Mouse, button);
            shown(&mut h, found);
            // While an import runs.
            let mut h = harness();
            h.push(ManageDialog::new(env.clone(), what, None, true));
            shown(&mut h, found);
        }
        // The import: a browser keeping a folder, importing, its report
        // with every kind of line (each line checked whole too: the
        // dialog's list shows the first few); desktop's pickers,
        // importing, its report.
        let (report, steps) = super::import_report::every_line();
        let views = if platform == Platform::Web {
            let mut texts: Vec<String> = steps
                .iter()
                .map(|s| super::import_report::step_text(s).into())
                .collect();
            for details in [false, true] {
                let view = ImportReportView::Files {
                    report: report.clone(),
                    details,
                };
                texts.push(view.summary());
                for (title, lines) in view.sections() {
                    texts.push(title);
                    texts.extend(lines);
                }
            }
            for failure in [
                None,
                Some(ImportFailure::NothingFound),
                Some(ImportFailure::System("QuotaExceededError".into())),
            ] {
                texts.push(
                    ImportReportView::Files {
                        report: ImportReport {
                            error: failure,
                            ..ImportReport::default()
                        },
                        details: false,
                    }
                    .summary(),
                );
            }
            checked(texts, found);
            vec![
                ImportView {
                    folders: true,
                    ..Default::default()
                },
                ImportView {
                    running: Some(steps[4].clone().into()),
                    ..Default::default()
                },
                ImportView {
                    report: Some(ImportReportView::Files {
                        report: report.clone(),
                        details: true,
                    }),
                    ..Default::default()
                },
            ]
        } else {
            vec![
                ImportView::default(),
                ImportView {
                    running: Some(steps[4].clone().into()),
                    ..Default::default()
                },
                ImportView {
                    report: Some(ImportReportView::Files {
                        report: report.clone(),
                        details: false,
                    }),
                    ..Default::default()
                },
            ]
        };
        for view in views {
            let mut h = harness();
            h.push(ImportDialog::new(
                env.clone(),
                Rc::new(RefCell::new(view)),
                None,
            ));
            shown(&mut h, found);
        }
    }
    // Sharing: what is shown, the list; the upload, the link, a failure.
    // An administrator's token, so that Forever shows too.
    let before = crate::state::settings::Settings::load();
    let mut admin = before.clone();
    admin.share_token = "walk-admin-token".into();
    admin.save();
    crate::state::share_access::heard(
        &admin.share_token,
        &ddi_library::share::ShareListing {
            role: ddi_library::share::roles::ADMIN.into(),
            shares: Vec::new(),
        },
    );
    for title in [Some("Song".to_string()), None] {
        let view = Rc::new(RefCell::new(ShareView::default()));
        let mut h = harness();
        h.push(ShareDialog::new(
            env.clone(),
            "Pack".into(),
            vec!["a".into(), "b".into()],
            title,
            view.clone(),
            None,
        ));
        shown(&mut h, found);
        h.tap(PointerKind::Mouse, "Expiry.1w");
        shown(&mut h, found);
        for state in [ShareState::Done, ShareState::Failed] {
            *view.borrow_mut() = ShareView {
                state,
                link: "https://example.org/s/x".into(),
                error: Some(ddi_library::share::ShareError::of(
                    "bg/clip.avi",
                    ddi_library::share::refusal(403, None),
                )),
                ..Default::default()
            };
            h.ui.broadcast(crate::Message::new(super::select::SHARE_CHANGED));
            shown(&mut h, found);
        }
    }
    before.save();
    // A chart's plays: none; a page of them, one removal armed.
    let row = |i: usize| PlayRow {
        id: format!("p{i}"),
        when: "2026-10-16 14:03".into(),
        grade: "AA".into(),
        score: "96.12%".into(),
        lamp: "FullCombo".into(),
        lamp_text: "FC".into(),
        ruleset: "ITG".into(),
        mods: "×2 · reverse".into(),
        autoplay: i == 0,
        best: i == 1,
        pending: i == 2,
        rejudged: i == 3,
    };
    for rows in [Vec::new(), (0..12).map(row).collect::<Vec<_>>()] {
        let some = !rows.is_empty();
        let mut h = harness();
        h.push(PlaysDialog::new(
            env.clone(),
            "Hard 9",
            Some(ddi_chart::simplify::Kind::WithoutCenter),
            rows,
            None,
        ));
        shown(&mut h, found);
        if some {
            h.tap(PointerKind::Mouse, "Older");
            shown(&mut h, found);
            h.tap(PointerKind::Mouse, "Remove");
            shown(&mut h, found);
        }
    }
    // The notices in full (their texts are the shells').
    let mut h = harness();
    h.push(NoticesDialog::new(
        env.clone(),
        vec![Notice {
            text: String::new(),
            link: None,
            error: false,
        }],
    ));
    shown(&mut h, found);
    // A phone's volume (More's Volume), muted: its line shows.
    let mut settings = crate::state::settings::Settings::load();
    let volume = settings.volume;
    settings.volume = 0.0;
    settings.save();
    let mut h = harness();
    h.push(VolumeDialog::new(env.clone(), None));
    shown(&mut h, found);
    settings.volume = volume;
    settings.save();
}

/// A list of actions (the editor's menus), page by page.
fn pages(h: &mut Harness, found: &mut BTreeSet<String>) {
    for _ in 0..12 {
        shown(h, found);
        if h.ui.bounds("NextPage").is_none() {
            return;
        }
        h.tap(PointerKind::Touch, "NextPage");
    }
}

/// Typed into the field being typed into, then Enter.
fn type_in(h: &mut Harness, text: &str) {
    for _ in 0..8 {
        h.key("Backspace", "Backspace");
    }
    h.send(crate::UiEvent::Text(crate::event::TextEvent::Commit(
        text.into(),
    )));
    h.key("Enter", "Enter");
}

/// The chart editor on `env`'s wording and everything it opens (with
/// `all`; else what that wording changes: the menu, the questions): its
/// panel and status lines, the menu page by page, the note tools, the
/// timing at the cursor and each change's form (typed too, and refused),
/// the song's and the chart's fields, tap tempo, the questions before
/// saving and leaving.
fn editor_walk(env: &Env, harness: &dyn Fn() -> Harness, all: bool, found: &mut BTreeSet<String>) {
    use super::editor::{ACTION, CHART, SONG, TIMING};
    let open = |new_song: bool| {
        let mut h = harness();
        h.push(sample::editor_screen(env, new_song));
        h.run(0.3);
        h
    };
    let pick = |h: &mut Harness, menu: &'static str, id: &str| {
        h.ui.broadcast(Message::new(menu).with("Action", Param::Str(id.into())));
        h.run(0.3);
    };
    let taps = |h: &mut Harness| {
        for i in 0..8 {
            h.ui.broadcast(
                Message::new("Editor.Tap").with("Time", Param::Num(1.0 + f64::from(i) * 0.5)),
            );
        }
    };
    // The menu, with what taps add to it.
    let mut h = open(false);
    taps(&mut h);
    h.key("Tab", "Tab");
    pages(&mut h, found);
    // Saving over the song, leaving it unsaved, leaving a new song.
    let mut h = open(false);
    let command = Modifiers {
        meta: true,
        ..Modifiers::default()
    };
    h.key_with("KeyS", "s", command);
    shown(&mut h, found);
    for new_song in [false, true] {
        let mut h = open(new_song);
        h.key("Escape", "Escape");
        shown(&mut h, found);
    }
    if !all {
        return;
    }
    // The screen, the taps' lines, and what keys say.
    let mut h = open(false);
    shown(&mut h, found);
    taps(&mut h);
    shown(&mut h, found);
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    for (code, key, modifiers) in [
        ("KeyK", "k", Modifiers::default()),
        ("KeyK", "K", shift),
        ("KeyV", "v", Modifiers::default()),
        ("KeyN", "n", Modifiers::default()),
        ("ArrowLeft", "ArrowLeft", Modifiers::default()),
        ("KeyG", "g", Modifiers::default()),
        ("KeyY", "Y", shift),
    ] {
        h.key_with(code, key, modifiers);
        shown(&mut h, found);
    }
    // The note tools, the timing, the song, the chart, tap tempo.
    for (key, id) in [
        (None, "tool"),
        (Some(("KeyT", "t")), "timing"),
        (Some(("KeyI", "i")), "song"),
        (Some(("KeyC", "c")), "chart"),
        (None, "tap-tempo"),
    ] {
        let mut h = open(false);
        match key {
            Some((code, key)) => {
                h.key(code, key);
            }
            None => pick(&mut h, ACTION, id),
        }
        pages(&mut h, found);
        if id == "tap-tempo" {
            h.tap(PointerKind::Touch, "Tap");
            shown(&mut h, found);
        }
    }
    // Each timing change's form, then typed, then a value refused. The
    // value field draws what is typed in it as it is (its widget's to
    // mark as data), so what is typed and the values it opens on have no
    // letters here: the speed's typed form ("1.5 2 beats") is left out.
    let segments = [
        "seg:bpm",
        "seg:stop",
        "seg:delay",
        "seg:warp",
        "seg:speed",
        "seg:scroll",
        "seg:fake",
        "seg:timesig",
        "seg:tickcount",
        "seg:combo",
        "seg:label",
        "offset",
    ];
    for id in segments {
        let mut h = open(false);
        pick(&mut h, TIMING, id);
        shown(&mut h, found);
        if id == "seg:speed" {
            continue;
        }
        if h.ui.bounds("Type").is_some() {
            h.tap(PointerKind::Touch, "Type");
            shown(&mut h, found);
        }
        type_in(&mut h, "-");
        shown(&mut h, found);
    }
    // The song's fields (of each kind, on no value or a number) and the
    // chart's.
    for id in [
        "subtitle",
        "background",
        "preview_start",
        "display_bpm",
        "artist_translit",
    ] {
        let mut h = open(false);
        pick(&mut h, SONG, id);
        shown(&mut h, found);
        if h.ui.bounds("Type").is_some() {
            h.tap(PointerKind::Touch, "Type");
            shown(&mut h, found);
        }
    }
    for id in ["add", "remove", "meter", "name", "description", "credit"] {
        let mut h = open(false);
        pick(&mut h, CHART, id);
        pages(&mut h, found);
        if id == "meter" {
            h.tap(PointerKind::Touch, "Type");
            type_in(&mut h, "-");
            shown(&mut h, found);
        }
    }
}

/// The multiplayer prototype's screens (`room.rs`): the gated start
/// menu, its home, the room in each phase with a song and without, its
/// Rules (in the lobby and locked) and More, song select choosing a
/// stage's song, and a chart refused.
fn room_walk(env: &Env, harness: &dyn Fn() -> Harness, found: &mut BTreeSet<String>) {
    use crate::state::room::{Refusal, RoomClient, Unsupported};
    for desktop in [false, true] {
        let mut h = harness();
        h.push(sample::start_screen(env, desktop));
        shown(&mut h, found);
    }
    let mut h = harness();
    h.push(sample::multiplayer_screen(env));
    shown(&mut h, found);
    let song = sample::bundled()
        .into_iter()
        .find(|s| s.charts.iter().any(|c| c.style == "dance-single"))
        .expect("a sample song with a Single chart");
    let chart = song
        .charts
        .iter()
        .find(|c| c.style == "dance-single")
        .unwrap()
        .clone();
    let room = RoomClient::shared(0, 1);
    // The room's song select: under the hidden option Settings on This
    // room first (round ST3), then from its button, the roster and its Add
    // custom, Players and More over it.
    rules_first(true);
    // What `show` opened, by name: a part renamed must not leave the
    // walk silently without its dialogs (review tests-8).
    let opened: std::cell::RefCell<std::collections::BTreeMap<&str, usize>> = Default::default();
    let count = |name: &'static str| *opened.borrow_mut().entry(name).or_default() += 1;
    let show = |h: &mut Harness, found: &mut BTreeSet<String>| {
        // A phone has Room settings in More, no button of their own.
        let wide = h.ui.viewport().screen.width >= 1000.0;
        shown(h, found);
        // The standings pop up by themselves after a stage: shown, closed.
        while h.ui.layers().last().is_some_and(|l| l.name != "select") {
            shown(h, found);
            h.key("Enter", "Enter");
            h.run(0.3);
        }
        for (open, inner) in [
            (super::select::ROOM_SETTINGS, Some("AddCustom")),
            ("KeyL", None),
            ("More", None),
        ] {
            // The room's screen went with its stage (its countdown
            // ended; the play is the shell's, and this walk's shell
            // plays none): nothing to open until the next room's
            // screen. Said, not passed over part by part: with the
            // screen there, a part not found fails below.
            if h.ui.layers().is_empty() {
                count("(no screen)");
                return;
            }
            if open == "KeyL" {
                if h.ui.bounds(super::select::PANEL_HEAD).is_some() {
                    // The wide layout's panel: a row's pop-over, the rail
                    // (L folds it and opens it again), then the Players
                    // pop-up from its head.
                    if let Some(b) = h.ui.bounds("Players.Row0") {
                        h.hover([(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0]);
                        h.run(0.1);
                        shown(h, found);
                        h.hover([2.0, 2.0]);
                    }
                    h.key("KeyL", "l");
                    h.run(0.3);
                    shown(h, found);
                    h.key("KeyL", "l");
                    h.run(0.3);
                    h.tap(PointerKind::Mouse, super::select::PANEL_HEAD);
                } else {
                    // The players (a phone's strip opens them, and L).
                    h.key("KeyL", "l");
                }
                h.run(0.3);
            } else if h.ui.bounds(open).is_none() {
                assert!(
                    !wide && open == super::select::ROOM_SETTINGS,
                    "the room's walk found no {open} to open (renamed?): its dialog is not walked \
                     ({:?}, {:?})",
                    h.ui.viewport().screen,
                    h.ui.layers()
                );
                continue;
            } else {
                h.tap(PointerKind::Mouse, open);
                // Settings comes in once song select has gone.
                if open == super::select::ROOM_SETTINGS {
                    h.run(0.5);
                }
            }
            count(open);
            assert_ne!(
                h.ui.layers().last().map(|l| l.name.as_str()),
                Some("select"),
                "{open} opened nothing"
            );
            shown(h, found);
            // This room's CPU opponents: their roster first, where its
            // Add custom is.
            if open == super::select::ROOM_SETTINGS
                && super::options_room::testing::has(env, super::options_room::CPUS)
                && h
                    .ui
                    .actor(&format!(
                        "{}.Button0",
                        super::options_room::card_of(env, super::options_room::CPUS)
                    ))
                    .is_some()
            {
                super::options_room::testing::press(h, env, super::options_room::CPUS, 0);
                shown(h, found);
            }
            if let Some(inner) = inner
                && h.ui.bounds(inner).is_some()
            {
                count(inner);
                // Below the dialog's fold (its rows scroll): into view.
                let at = h.centre(inner);
                h.wheel_lines(at, [0.0, 40.0]);
                h.run(0.3);
                h.tap(PointerKind::Mouse, inner);
                shown(h, found);
                h.key("Escape", "Escape");
                h.run(0.3);
                if open == super::select::ROOM_SETTINGS {
                    // The roster under it.
                    h.key("Escape", "Escape");
                    h.run(0.3);
                }
            }
            h.key("Escape", "Escape");
            h.run(0.3);
        }
    };
    let mut h = harness();
    h.push(sample::room_screen(env, room.clone()));
    shown(&mut h, found);
    rules_first(false);
    // Settings on This room over the room: Back to it.
    assert_eq!(env.state.borrow().section, super::options_room::SECTION);
    h.key("Escape", "Escape");
    h.run(0.5);
    show(&mut h, found);
    // The lobby's pass opened each of them (a wide screen: Rules and
    // their Add custom too).
    {
        let wide = h.ui.viewport().screen.width >= 1000.0;
        let opened = opened.borrow();
        let mut want = vec!["KeyL", "More"];
        if wide {
            want.extend([super::select::ROOM_SETTINGS, "AddCustom"]);
        }
        for name in want {
            assert!(opened.get(name).is_some_and(|n| *n > 0), "{name} never opened: {opened:?}");
        }
    }
    // A pick refused, then made: the prompt with Ready and its players,
    // ready, counting down, on, sitting out; stopped.
    if let Some(double) = song.charts.iter().find(|c| c.style != "dance-single") {
        assert!(room.borrow_mut().pick(&song, double).is_err());
        shown(&mut h, found);
        room.borrow_mut().clear_refusal();
    }
    room.borrow_mut().pick(&song, &chart).unwrap();
    show(&mut h, found);
    let stage = room.borrow().stages()[0].id;
    let quiet: super::room::RoomShell = Rc::new(|_, _| {});
    let prompt = |h: &mut Harness, found: &mut BTreeSet<String>| {
        let state = Rc::new(std::cell::RefCell::new(
            super::prompt::PromptState::default(),
        ));
        state.borrow_mut().info.title = ddi_l10n::UiText::data(&song.title).into();
        h.push(
            super::prompt::PromptScreen::new(env.clone(), state, Rc::new(|_, _| {})).with_room(
                room.clone(),
                stage,
                quiet.clone(),
            ),
        );
        shown(h, found);
    };
    let mut hp = harness();
    prompt(&mut hp, found);
    for job in room.borrow_mut().take_load_jobs() {
        room.borrow_mut().finish_load(&job, Ok(()));
    }
    room.borrow_mut().set_ready(true).unwrap();
    show(&mut h, found);
    let mut hp = harness();
    prompt(&mut hp, found);
    room.borrow_mut().tick(10_000);
    show(&mut h, found);
    room.borrow_mut().stop_match().unwrap();
    show(&mut h, found);
    // Another practice: during its match, This room (its statement, a
    // card marked, the bar, Apply and restart's question), then the
    // restart (the stopped match's standings, the status line for the new
    // rules).
    {
        let room = RoomClient::shared(0, 1);
        room.borrow_mut().set_rules_seen(true);
        let mut h = harness();
        h.push(sample::room_screen(env, room.clone()));
        h.run(0.5);
        room.borrow_mut().pick(&song, &chart).unwrap();
        h.run(0.5);
        // Where the footer has the room's settings (a phone has them in
        // More).
        let wide = h.ui.bounds(super::select::ROOM_SETTINGS).is_some();
        if wide {
            use super::options_room::testing;
            h.tap(PointerKind::Mouse, super::select::ROOM_SETTINGS);
            h.run(0.3);
            shown(&mut h, found);
            testing::step(&mut h, env, "room.difficulty", 1);
            shown(&mut h, found);
            // The bar's Apply and restart.
            testing::press(&mut h, env, super::options_room::APPLY, 0);
            shown(&mut h, found);
            h.tap(PointerKind::Mouse, "Confirm");
            h.run(0.5);
            shown(&mut h, found);
            h.key("Escape", "Escape");
            h.run(0.5);
        }
        assert_eq!(
            room.borrow().state().phase.kind().match_running(),
            !wide,
            "restarted"
        );
        show(&mut h, found);
    }
    // A third: a change held in the lobby as the match starts (round RHC),
    // the line under the bar saying where it lands now.
    {
        let room = RoomClient::shared(0, 1);
        room.borrow_mut().set_rules_seen(true);
        let mut h = harness();
        h.push(sample::room_screen(env, room.clone()));
        h.run(0.5);
        if h.ui.bounds(super::select::ROOM_SETTINGS).is_some() {
            use super::options_room::{APPLY, card_index, testing};
            h.tap(PointerKind::Mouse, super::select::ROOM_SETTINGS);
            h.run(0.3);
            testing::step(&mut h, env, "room.difficulty", 1);
            room.borrow_mut().pick(&song, &chart).unwrap();
            h.run(0.5);
            for _ in 0..3 {
                if super::test_kit::top(&h) == "options" {
                    break;
                }
                h.key("Escape", "Escape");
                h.run(0.5);
            }
            let i = card_index(env, APPLY);
            let note = format!("Option{i}.Note0");
            assert!(super::test_kit::there(&h, &note), "the line under the bar");
            shown(&mut h, found);
        }
    }
    let mut h = harness();
    h.push(super::room_dialogs::NoticeDialog::refusal(
        env.clone(),
        &Refusal::Chart(Unsupported::Layout {
            style: "dance-double".into(),
        }),
    ));
    shown(&mut h, found);
    // Every refusal's words.
    use ddi_room::{CapExceeded, Rejection, RulesProblem};
    for r in [
        Rejection::NoContent,
        Rejection::NotEnoughReady {
            ready_humans: 0,
            competitors: 1,
        },
        Rejection::StageStarted,
        Rejection::WrongPhase {
            phase: ddi_room::PhaseKind::Stage,
        },
        Rejection::Unauthorized {
            capability: ddi_room::Capability::ChooseContent,
        },
        Rejection::NotPicker { picker: None },
        Rejection::InvalidRules(RulesProblem::StageCount { stages: 0, max: 16 }),
        Rejection::InvalidRules(RulesProblem::OverCap(CapExceeded {
            requested: 9,
            cap: 8,
        })),
        Rejection::InvalidRules(RulesProblem::TooFewSeats { seats: 1, min: 2 }),
        Rejection::Cap(CapExceeded {
            requested: 10,
            cap: 9,
        }),
        Rejection::WatchOnly,
        Rejection::InvalidRules(RulesProblem::EliminationWithLateEntry),
        Rejection::UnknownClient,
        // Choosing by the group (revision 22).
        Rejection::NotGroupChoice,
        Rejection::CannotChoose {
            why: ddi_room::NoChoice::Watching,
        },
        Rejection::CannotChoose {
            why: ddi_room::NoChoice::NextMatch,
        },
        Rejection::CannotChoose {
            why: ddi_room::NoChoice::OutForMatch,
        },
        Rejection::Repeated {
            rule: ddi_room::Repeats::NotInARow,
        },
        Rejection::Repeated {
            rule: ddi_room::Repeats::NotInAMatch,
        },
        Rejection::GroupChooses,
    ] {
        checked(
            vec![super::room::refusal_text(&Refusal::Room(r)).into()],
            found,
        );
        let mut h = harness();
        h.push(super::room_dialogs::NoticeDialog::refusal(
            env.clone(),
            &Refusal::Room(Rejection::UnknownClient),
        ));
        shown(&mut h, found);
    }
    // The group's draw's reveal (revision 22), over a room whose list
    // has nothing: its heading, the reel's lines and the result.
    let mut h = harness();
    h.push(super::room_reveal::RevealDialog::for_room(
        env.clone(),
        room.clone(),
        ddi_room::DrawRecord {
            stage: ddi_room::StageId(1),
            entries: vec![ddi_room::DrawEntry {
                participant: ddi_room::ParticipantId(1),
                song: ddi_room::RoomSongId(1),
                chart: ddi_room::ChartKey::new("c"),
            }],
            winner: 0,
            roll: 0,
            at: ddi_room::Millis(0),
        },
    ));
    shown(&mut h, found);
    use crate::state::room::LoadProblem;
    for r in [
        Refusal::Preparing,
        Refusal::Load(LoadProblem::Unreadable),
        Refusal::Load(LoadProblem::Changed),
        Refusal::Load(LoadProblem::CpuCannotPlay),
        Refusal::Load(LoadProblem::PlanMismatch),
        Refusal::Load(LoadProblem::OverLimit(crate::state::room::limits::Limit::Pieces)),
        Refusal::OverLimit(crate::state::room::limits::Limit::Bytes),
        Refusal::OverLimits {
            first: crate::state::room::limits::Limit::Charts,
            songs: 3,
        },
    ] {
        checked(vec![super::room::refusal_text(&r).into()], found);
    }
    for skills in [
        "balanced",
        "stream",
        "jacks",
        "chords",
        "stamina",
        "technical",
        "1,1,1,1,1,1,0.9",
    ] {
        checked(
            vec![super::room::personality_text(Some(skills)).into()],
            found,
        );
    }
    // A match played (M3): the standings with the player's result and
    // the places, the match's results, a stopped match's partial ones.
    use ddi_room::{Finish, Finisher};
    let report = |room: &crate::state::room::SharedRoom, last: bool| {
        let mut r = room.borrow_mut();
        r.pick(&song, &chart).unwrap();
        for job in r.take_load_jobs() {
            r.finish_load(&job, Ok(()));
        }
        r.set_ready(true).unwrap();
        let now = r.now_ms() + 3_000;
        r.tick(now);
        let order = r.take_stage_order().unwrap();
        let mut ranking: Vec<Vec<Finisher>> = order
            .cpus
            .iter()
            .map(|c| {
                vec![Finisher {
                    participant: c.participant,
                    finish: Finish::Eliminated,
                }]
            })
            .collect();
        let me = vec![Finisher {
            participant: order.me,
            finish: Finish::Survived,
        }];
        if last {
            ranking.push(me);
        } else {
            ranking.insert(0, me);
        }
        r.report_stage(order.stage, ranking, false).unwrap();
    };
    for stop in [false, true] {
        let room = RoomClient::shared(0, 1);
        room.borrow_mut().set_rules_seen(true);
        let rules = ddi_room::MatchRules {
            stages: 2,
            ..room.borrow().rules().clone()
        };
        room.borrow_mut().save_rules(rules).unwrap();
        let mut h = harness();
        h.push(sample::room_screen(env, room.clone()));
        shown(&mut h, found);
        report(&room, false);
        // The standings pop up; Continue; song select between stages.
        shown(&mut h, found);
        h.key("Enter", "Enter");
        show(&mut h, found);
        if stop {
            room.borrow_mut().stop_match().unwrap();
        } else {
            report(&room, true);
        }
        shown(&mut h, found);
        h.key("Enter", "Enter");
        show(&mut h, found);
    }
    // A stage due while the player is on a screen over the room: the
    // notice, for a stage to play and for one to watch.
    for watch in [false, true] {
        let room = RoomClient::shared(0, 1);
        room.borrow_mut().set_rules_seen(true);
        if watch {
            room.borrow_mut().set_intent(ddi_room::Intent::Watch).unwrap();
        }
        room.borrow_mut().pick(&song, &chart).unwrap();
        let jobs = room.borrow_mut().take_load_jobs();
        for job in jobs {
            room.borrow_mut().finish_load(&job, Ok(()));
        }
        let mut h = harness();
        h.push(sample::options_screen(env, None));
        let notice = super::room::DueDialog::due(env, &room, Rc::new(|_| {})).expect("due");
        assert!(h.ui.push_dialog(notice));
        shown(&mut h, found);
        assert_eq!(h.ui.layers().last().unwrap().name, super::room::DUE_NOTICE);
    }
    // A stage's results, its prompt's note, its play's column and every
    // kind of the player's stage result.
    let mut h = harness();
    let mut data = sample::results();
    data.kind = super::data::ResultsKind::Stage;
    h.push(super::results::ResultsScreen::new(
        env.clone(),
        data,
        Default::default(),
    ));
    shown(&mut h, found);
    use ddi_l10n::msg::room as m;
    // A stage's results over its room (feedback round B): the Standings
    // tab after a middle stage and after the last (the match's result on
    // top), with how everyone performed (one out, one who left), then
    // the Graphs tab; and the lines' words while a result has not come.
    {
        use super::results::ResultsScreen;
        let room = RoomClient::shared(0, 1);
        room.borrow_mut().set_rules_seen(true);
        let rules = ddi_room::MatchRules {
            stages: 2,
            ..room.borrow().rules().clone()
        };
        room.borrow_mut().save_rules(rules).unwrap();
        for last in [false, true] {
            let order = {
                let mut r = room.borrow_mut();
                r.pick(&song, &chart).unwrap();
                for job in r.take_load_jobs() {
                    r.finish_load(&job, Ok(()));
                }
                r.set_ready(true).unwrap();
                let now = r.now_ms() + 3_000;
                r.tick(now);
                r.take_stage_order().unwrap()
            };
            let ids: Vec<_> = std::iter::once(order.me)
                .chain(order.cpus.iter().map(|c| c.participant))
                .collect();
            let finishes = [
                Finish::Survived,
                Finish::Survived,
                Finish::Eliminated,
                Finish::Forfeit,
            ];
            let ranking = ids
                .iter()
                .zip(finishes)
                .map(|(participant, finish)| {
                    vec![Finisher {
                        participant: *participant,
                        finish,
                    }]
                })
                .collect();
            let details = ids
                .iter()
                .zip(finishes)
                .map(|(participant, finish)| {
                    let out = finish == Finish::Eliminated;
                    (
                        *participant,
                        ddi_room::RunDetail {
                            percent: Some(9_512),
                            grade: "AA".into(),
                            life_ppm: if out { 0 } else { 640_000 },
                            out_at_ms: out.then_some(62_000),
                            max_combo: 120,
                            tiers: vec![100, 40, 9, 0, 0, 0, 1],
                            attacks: Some(2),
                            shocks: Some(1),
                            // The player's own chart, named under them.
                            chart: (*participant == order.me).then(|| "Challenge".into()),
                            ..Default::default()
                        },
                    )
                })
                .collect();
            room.borrow_mut()
                .report_played(order.stage, ddi_room::Run::Forfeit, ranking, false, details)
                .unwrap();
            // The player's own marks (round A1): every one, in their row
            // and under Stats.
            room.borrow_mut().set_stage_marks(
                order.stage,
                ddi_library::announcer::BattleMark::ALL.to_vec(),
            );
            let mut data = sample::results();
            data.kind = super::data::ResultsKind::Stage;
            let mut h = harness();
            h.push(
                ResultsScreen::new(env.clone(), data, Default::default())
                    .with_room(room.clone(), order.stage),
            );
            shown(&mut h, found);
            if last {
                assert_eq!(
                    env.state.borrow().stage.as_ref().map(|v| v.winners.len()),
                    Some(1),
                    "the match's result is shown"
                );
            }
            // Every tab (round RT: Stage, Standings, Stats, Graphs), then
            // back.
            for key in ["ArrowRight"; 3].into_iter().chain(["ArrowLeft"; 3]) {
                h.key(key, key);
                shown(&mut h, found);
            }
            // The marks as icons (round A1), their names on the focus
            // walk's coming onto them; on a phone under a long name, those
            // that do not fit counted.
            super::results::forget_tab();
            let mut data = sample::results();
            data.kind = super::data::ResultsKind::Stage;
            let mut hi = harness();
            hi.push(
                ResultsScreen::new(env.clone(), data, Default::default())
                    .with_room(room.clone(), order.stage),
            );
            // At rest (a split stage's view has moved to the Standings by
            // itself), back to the Stage tab.
            hi.run(3.0);
            hi.key("ArrowLeft", "ArrowLeft");
            hi.run(0.3);
            for _ in 0..20 {
                if hi.ui.focused() == Some("Marks") {
                    break;
                }
                hi.pad(crate::nav::MenuAction::Down, true);
                hi.pad(crate::nav::MenuAction::Down, false);
                hi.run(0.05);
            }
            assert_eq!(hi.ui.focused(), Some("Marks"));
            shown(&mut hi, found);
            super::results::forget_tab();
            let mut data = sample::results();
            data.kind = super::data::ResultsKind::Stage;
            let mut hp = Harness::new(super::COMPACT, [390.0, 844.0], 1.0, TextMode::Own);
            hp.push(
                ResultsScreen::new(env.clone(), data, Default::default())
                    .with_room(room.clone(), order.stage),
            );
            hp.run(3.0);
            hp.key("ArrowLeft", "ArrowLeft");
            // (With no room after the name nor beside the chart under it.)
            room.borrow_mut()
                .set_own_name(Some("A name far too long for any room it has".into()));
            hp.run(0.1);
            assert!(hp.ui.actor("Marks.More").is_some(), "a count");
            shown(&mut hp, found);
            room.borrow_mut().set_own_name(None);
            super::results::forget_tab();
            // The same stage's results as someone who watched it has
            // them: the stage's winner where their own play would be.
            let mut data = sample::results();
            data.kind = super::data::ResultsKind::Stage;
            let mut hw = harness();
            hw.push(
                ResultsScreen::new(env.clone(), data, Default::default())
                    .with_room(room.clone(), order.stage)
                    .watched(),
            );
            shown(&mut hw, found);
            for _ in 0..2 {
                hw.key("ArrowRight", "ArrowRight");
                shown(&mut hw, found);
            }
        }
        checked(
            vec![
                m::table_playing().into(),
                m::table_waiting().into(),
                m::table_sent().into(),
                m::table_taken().into(),
                m::table_shocks().into(),
                m::table_chart().into(),
                m::table_went_out().into(),
                m::table_points().into(),
                m::summary_sent(ddi_l10n::UiText::data("Mira ×2")).into(),
                m::summary_sent_none().into(),
                m::summary_taken(ddi_l10n::UiText::data("Tobi")).into(),
                m::summary_taken_none().into(),
                m::summary_shocks(3).into(),
                m::table_title(2, 4).into(),
            ],
            found,
        );
    }
    // M8 round 3: a match with attacks. The room's song select and the
    // Players pop-up with everyone's attack policy, and the stage's
    // prompt with the player's own, each of the three.
    {
        let room = RoomClient::shared(0, 1);
        room.borrow_mut().set_rules_seen(true);
        let mut rules = room.borrow().rules().clone();
        rules.set_attacks(true);
        room.borrow_mut().save_rules(rules).unwrap();
        let mut h = harness();
        h.push(sample::room_screen(env, room.clone()));
        shown(&mut h, found);
        let mut hd = harness();
        hd.push(super::room_dialogs::PlayersDialog::new(
            env.clone(),
            room.clone(),
        ));
        shown(&mut hd, found);
        room.borrow_mut().pick(&song, &chart).unwrap();
        let stage = room.borrow().stages()[0].id;
        let quiet: super::room::RoomShell = Rc::new(|_, _| {});
        for _ in 0..3 {
            let state = Rc::new(std::cell::RefCell::new(
                super::prompt::PromptState::default(),
            ));
            state.borrow_mut().info.title = ddi_l10n::UiText::data(&song.title).into();
            let mut hp = harness();
            hp.push(
                super::prompt::PromptScreen::new(env.clone(), state, Rc::new(|_, _| {}))
                    .with_room(room.clone(), stage, quiet.clone()),
            );
            shown(&mut hp, found);
            assert!(
                hp.ui.actor("Opt.room.targeting").is_some(),
                "the policy's row"
            );
            room.borrow_mut().cycle_targeting().unwrap();
        }
        use ddi_room::attacks::Targeting;
        checked(
            Targeting::ALL
                .iter()
                .flat_map(|t| {
                    [
                        super::room::policy_word(*t).into(),
                        super::room::policy_about(*t).into(),
                    ]
                })
                .chain([m::play_attack_waiting().into(), m::targeting().into()])
                .collect(),
            found,
        );
    }
    let mut info = super::prompt::PromptInfo::default();
    // (Practice with its attacks turned off: said. An online room's has
    // none to turn off: nothing said.)
    let practice = crate::state::room::StageRules::default();
    info.set_stage(super::prompt::StageLine {
        number: 1,
        stages: 4,
        cpus: 3,
        others: 0,
        rules: &practice,
        attacks: Some(false),
        adaptive_offered: true,
    });
    let mut online = super::prompt::PromptInfo::default();
    let hard = crate::state::room::StageRules {
        difficulty: ddi_room::MatchDifficulty::Hard,
        boos: true,
        charts: ddi_room::Charts::Adaptive,
        easiest: ddi_room::AtEasiest::Out,
        ..Default::default()
    };
    online.set_stage(super::prompt::StageLine {
        number: 2,
        stages: 4,
        cpus: 2,
        others: 2,
        rules: &hard,
        attacks: None,
        adaptive_offered: true,
    });
    checked(
        vec![
            info.mods,
            online.mods,
            m::play_out().into(),
            m::play_won().into(),
            // Before it, attacks still to come (`settlement-v1`).
            m::play_last_standing().into(),
            m::watch_cue_last_standing("Ava").into(),
            // A change of the rules from a later stage (2026-11-13): the
            // status line, its refusals, the Standings' marks.
            m::status_rules_change(
                3,
                super::room::change_words(
                    &ddi_room::MatchRules::hosted(),
                    &{
                        let mut r = ddi_room::MatchRules::hosted();
                        r.difficulty = ddi_room::MatchDifficulty::Hard;
                        r.boos = true;
                        r.charts = ddi_room::Charts::Adaptive;
                        r.set_attacks(true);
                        r
                    },
                    true,
                )
                .unwrap(),
                m::status_pick_next(3),
            )
            .into(),
            super::room::change_words(
                &{
                    let mut r = ddi_room::MatchRules::hosted();
                    r.difficulty = ddi_room::MatchDifficulty::Hard;
                    r.boos = true;
                    r.charts = ddi_room::Charts::Adaptive;
                    r.set_attacks(true);
                    r
                },
                &ddi_room::MatchRules::hosted(),
                true,
            )
            .unwrap()
            .into(),
            m::rules_change_timing("easy").into(),
            m::refused_rules_later().into(),
            m::refused_rules_no_stage().into(),
            m::table_rules_changed("DDI").into(),
            m::results_rules_changed(2, "DDI").into(),
            m::rules_running_stage(1, 4).into(),
            m::rules_destination().into(),
            m::rules_destination_stage(2).into(),
            m::rules_destination_next().into(),
            // Points from a later stage (2026-11-13).
            m::rules_stage_only_note_points().into(),
            m::rules_points_shift(3, "medium", "yes").into(),
            m::rules_points_shift(3, "strong", "no").into(),
            m::rules_change_points("mild").into(),
            m::rules_change_points("strong").into(),
            // The audience's page's Watch for a stage being played.
            m::audience_watch_stage().into(),
            // A battle's moments shown beside the play.
            m::play_cue_match_begin().into(),
            m::play_cue_stage_begin(2).into(),
            m::play_cue_final_stage().into(),
            m::play_cue_life_critical().into(),
            m::play_cue_survivors(2).into(),
            m::play_cue_eliminated().into(),
            m::play_cue_stage_drawn().into(),
            m::play_cue_attack_incoming().into(),
            m::play_cue_attack_launched().into(),
        ],
        found,
    );
    for finish in [Finish::Survived, Finish::Eliminated, Finish::Forfeit] {
        let mark = crate::state::room::StageMark {
            number: 2,
            placement: ddi_room::Placement {
                participant: ddi_room::ParticipantId(1),
                place: 2,
                finish,
                points: ddi_room::Points::ratio(5, 2),
            },
            field: 4,
        };
        checked(vec![super::room::mark_text(&mark)], found);
    }
}

/// Online rooms (M5c): the home signed out, signing in on desktop
/// (waiting, canceled, failed) and signed in with the invite field; an
/// invite's page in each state; the online room as its owner and as a
/// member, its connection's states, the development stop and More.
fn online_walk(env: &Env, harness: &dyn Fn() -> Harness, found: &mut BTreeSet<String>) {
    use super::online::{OnlinePage, OnlineScreen};
    use super::online_home::Home;
    use crate::state::online::tests::{INVITE, ME, err, ok, rig};
    use crate::state::online::{Dest, Platform};
    let quiet = || -> super::online::OnlineShell { Rc::new(|_, _| {}) };
    // The home, signed out, on both shells; then signing in on desktop.
    for platform in [Platform::Web, Platform::Desktop] {
        let r = rig(platform, Box::new(|_| err(401, "signed_out")));
        let mut h = harness();
        h.push(Home::new(env.clone(), r.online.clone(), quiet()));
        shown(&mut h, found);
    }
    let attempt = r#"{"attempt_id":"a1","poll_secret":"s1","open_url":"u","user_code":"ABC234","expires_at_ms":9}"#;
    let r = rig(
        Platform::Desktop,
        Box::new(move |req| match req.path.as_str() {
            "/auth/attempts" => ok(attempt),
            "/me" => err(401, "signed_out"),
            _ => None,
        }),
    );
    let mut h = harness();
    h.push(Home::new(env.clone(), r.online.clone(), quiet()));
    r.online.borrow_mut().sign_in(Dest::Create);
    shown(&mut h, found);
    r.online.borrow_mut().cancel_sign_in();
    shown(&mut h, found);
    // Round TW3: desktop's trip through Twitch for a feature, its own
    // dialog: connecting, the code to type, not connected.
    let r = rig(
        Platform::Desktop,
        Box::new(move |req| match req.path.as_str() {
            "/auth/attempts" => ok(attempt),
            "/me" => err(401, "signed_out"),
            _ => None,
        }),
    );
    r.online.borrow_mut().connect_twitch(Dest::Home, "chat");
    let mut h = harness();
    h.push(Home::new(env.clone(), r.online.clone(), quiet()));
    h.push(super::online_home::SignInDialog::connecting(
        env.clone(),
        r.online.clone(),
        Dest::Home,
        "chat",
        None,
    ));
    shown(&mut h, found);
    r.online.borrow_mut().poll(1);
    shown(&mut h, found);
    r.online.borrow_mut().cancel_sign_in();
    shown(&mut h, found);
    // Round RD: the host's trip, asked for by making a private room: why,
    // and the code.
    let r = rig(
        Platform::Desktop,
        Box::new(move |req| match req.path.as_str() {
            "/auth/attempts" => ok(attempt),
            "/me" => err(401, "signed_out"),
            _ => None,
        }),
    );
    r.online.borrow_mut().connect_twitch_for(Dest::Create, "bans", None);
    let mut h = harness();
    h.push(Home::new(env.clone(), r.online.clone(), quiet()));
    h.push(super::online_home::SignInDialog::connecting(
        env.clone(),
        r.online.clone(),
        Dest::Create,
        "bans",
        None,
    ));
    shown(&mut h, found);
    r.online.borrow_mut().poll(1);
    shown(&mut h, found);
    // A sign-in's code on its plate, its copy refused by the clipboard,
    // then copied.
    let r = rig(
        Platform::Desktop,
        Box::new(move |req| match req.path.as_str() {
            "/auth/attempts" => ok(attempt),
            "/me" => err(401, "signed_out"),
            _ => None,
        }),
    );
    r.online.borrow_mut().sign_in(Dest::Home);
    r.online.borrow_mut().poll(0);
    let mut h = harness();
    h.push(super::online_home::SignInDialog::new(
        env.clone(),
        r.online.clone(),
        Dest::Home,
        Rc::new(std::cell::Cell::new(true)),
    ));
    shown(&mut h, found);
    for copied in [false, true] {
        h.tap(PointerKind::Mouse, super::online_home::CODE);
        h.answer_copy(copied);
        shown(&mut h, found);
    }
    // Signed in: the account, Sign out, the invite field and its refusal.
    let r = rig(
        Platform::Desktop,
        Box::new(|req| match req.path.as_str() {
            "/me" => ok(ME),
            _ => err(409, "room_limit"),
        }),
    );
    let mut h = harness();
    h.push(Home::new(env.clone(), r.online.clone(), quiet()));
    shown(&mut h, found);
    r.online.borrow_mut().private_room();
    shown(&mut h, found);
    // Join room, its field and its refusal; the home's sign-in dialog
    // asked for from the footer, signed out.
    let r = rig(Platform::Web, Box::new(|_| err(401, "signed_out")));
    let mut h = harness();
    h.push(OnlineScreen::new(
        env.clone(),
        r.online.clone(),
        OnlinePage::JoinLink,
        quiet(),
    ));
    shown(&mut h, found);
    let mut h = harness();
    h.push(Home::new(env.clone(), r.online.clone(), quiet()));
    h.run(0.5);
    h.tap(crate::PointerKind::Mouse, super::online_home::ACCOUNT);
    shown(&mut h, found);
    // An invite's page: reading, each admission, each refusal.
    let previews = [
        None,
        ok(
            r#"{"room_id":"Room000001","room_name":"After Hours","host_display_name":"Alice","phase":"lobby","admission":"open","members":2}"#,
        ),
        ok(
            r#"{"room_id":"Room000001","room_name":"After Hours","host_display_name":"Alice","phase":"stage","admission":"next_match","members":1}"#,
        ),
        ok(
            r#"{"room_id":"Room000001","room_name":"After Hours","host_display_name":"Alice","phase":"lobby","admission":"closed","members":3}"#,
        ),
        ok(
            r#"{"room_id":"Room000001","room_name":"After Hours","host_display_name":"Alice","phase":"lobby","admission":"full","members":32}"#,
        ),
        ok(
            r#"{"room_id":"Room000001","room_name":"After Hours","host_display_name":"Alice","phase":"lobby","admission":"open","players_full":true,"members":9}"#,
        ),
        ok(
            r#"{"room_id":"Room000001","room_name":"After Hours","host_display_name":"Alice","phase":"lobby","admission":"open","kind":"watch","members":2}"#,
        ),
        err(410, "invite_expired"),
        err(403, "invite_rotated"),
        err(404, "invite_unknown"),
        err(410, "room_closed"),
        err(500, "worker_error"),
        Some(crate::state::online::api::ApiResponse::unreachable()),
    ];
    for (signed_in, preview) in [false, true]
        .into_iter()
        .flat_map(|s| previews.iter().cloned().map(move |p| (s, p)))
    {
        let p = std::cell::RefCell::new(preview);
        let r = rig(
            Platform::Web,
            Box::new(move |req| match req.path.as_str() {
                "/me" if signed_in => ok(ME),
                "/me" => err(401, "signed_out"),
                _ => p.borrow_mut().take(),
            }),
        );
        let mut h = harness();
        h.push(OnlineScreen::new(
            env.clone(),
            r.online.clone(),
            OnlinePage::Invite(INVITE.into()),
            quiet(),
        ));
        shown(&mut h, found);
    }
    // The online room's song list (revision 17): both tabs, a song added
    // from My songs and its row on Room songs for each, More's items
    // there; then the list's refusal of the same song again.
    {
        use crate::state::online::tests::room::{client, person, tick};
        use ddi_room::fake::FakeServer;
        use ddi_room::{Identity, Intent, ManualClock, RoomPolicy};
        let clock = ManualClock::new(1_000);
        let server = FakeServer::hosted(
            "Room000001",
            Identity::new("dev:alice"),
            "alice",
            RoomPolicy::default(),
            clock.clone(),
        )
        .shared();
        server
            .borrow_mut()
            .join(Identity::new("dev:bob"), "bob", Intent::Play)
            .unwrap();
        let alice = Rc::new(std::cell::RefCell::new(client(&server, person(&server, "alice"), "alice", 1_000)));
        let bob = Rc::new(std::cell::RefCell::new(client(&server, person(&server, "bob"), "bob", 1_000)));
        let mut ha = harness();
        ha.push(sample::room_screen(env, alice.clone()));
        let mut hb = harness();
        hb.push(sample::room_screen(env, bob.clone()));
        let step = |ms: u64| {
            tick(&clock, &mut [&mut alice.borrow_mut(), &mut bob.borrow_mut()], ms);
        };
        step(400);
        shown(&mut ha, found);
        shown(&mut hb, found);
        ha.tap(PointerKind::Mouse, super::select::TAB_MINE_NAME);
        shown(&mut ha, found);
        ha.key("Enter", "Enter");
        step(400);
        step(400);
        shown(&mut ha, found);
        ha.key("Enter", "Enter");
        step(400);
        shown(&mut ha, found);
        ha.tap(PointerKind::Mouse, super::select::TAB_ROOM_NAME);
        step(400);
        shown(&mut ha, found);
        shown(&mut hb, found);
        ha.tap(PointerKind::Mouse, "More");
        shown(&mut ha, found);
        ha.key("Escape", "Escape");
        hb.tap(PointerKind::Mouse, "More");
        shown(&mut hb, found);
        hb.key("Escape", "Escape");
        shown(&mut hb, found);
    }
    // The online room: an owner and a member over the fake room, through
    // its states.
    use crate::state::online::tests::room::{client, person, song, tick};
    use ddi_room::fake::{FakeServer, Fault};
    use ddi_room::{Identity, Intent, ManualClock, ParticipantId, RoomPolicy};
    let clock = ManualClock::new(1_000);
    let server = FakeServer::hosted(
        "Room000001",
        Identity::new("dev:alice"),
        "alice",
        RoomPolicy::default(),
        clock.clone(),
    )
    .shared();
    server
        .borrow_mut()
        .join(Identity::new("dev:bob"), "bob", Intent::Play)
        .unwrap();
    let alice = Rc::new(std::cell::RefCell::new(client(
        &server,
        person(&server, "alice"),
        "alice",
        1_000,
    )));
    let bob = Rc::new(std::cell::RefCell::new(client(
        &server,
        person(&server, "bob"),
        "bob",
        1_000,
    )));
    // Under the hidden option: each one's This room first.
    rules_first(true);
    let mut ha = harness();
    ha.push(sample::room_screen(env, alice.clone()));
    let mut hb = harness();
    hb.push(sample::room_screen(env, bob.clone()));
    shown(&mut ha, found);
    let step = |ms: u64| {
        tick(
            &clock,
            &mut [&mut alice.borrow_mut(), &mut bob.borrow_mut()],
            ms,
        );
    };
    step(400);
    // Each one's This room first (Bob's read only), then the room.
    for h in [&mut ha, &mut hb] {
        shown(h, found);
        h.key("Escape", "Escape");
        h.run(0.5);
        shown(h, found);
    }
    rules_first(false);
    // One picker at a time: Bob, made co-host, follows with Pick songs
    // (the header's button, the footer's hint, More's item); he takes the
    // pick and Alice follows him; with nobody choosing, what each is told;
    // then Alice has it again.
    let co_host = |on| {
        server
            .borrow_mut()
            .authority(ddi_room::Command::SetCoHost {
                participant: ParticipantId(2),
                on,
            })
            .unwrap();
    };
    co_host(true);
    step(400);
    shown(&mut ha, found);
    shown(&mut hb, found);
    // The host's: the Players pop-up with Roles, a co-host's and a
    // member's buttons, the question before the room is handed over. A
    // member's Players pop-up says what the room does if its host leaves.
    for h in [&mut ha, &mut hb] {
        // More's item (a wide screen has no button for it).
        h.tap(PointerKind::Mouse, "More");
        h.run(0.3);
        h.tap(PointerKind::Mouse, "Item.players");
        shown(h, found);
    }
    hb.tap(PointerKind::Mouse, "Close");
    hb.run(0.3);
    ha.tap(PointerKind::Mouse, super::room_dialogs::HOST_OPTIONS);
    shown(&mut ha, found);
    ha.tap(PointerKind::Mouse, "CoHost.2");
    step(400);
    shown(&mut ha, found);
    ha.tap(PointerKind::Mouse, "MakeHost.2");
    shown(&mut ha, found);
    ha.tap(PointerKind::Mouse, "Cancel");
    ha.run(0.3);
    ha.tap(PointerKind::Mouse, "CoHost.2");
    step(400);
    shown(&mut ha, found);
    // Bob held to watching (the watch-only link): Let play and the line
    // under his name, then let.
    server
        .borrow_mut()
        .authority(ddi_room::Command::SetWatchOnly {
            participant: ParticipantId(2),
            on: true,
        })
        .unwrap();
    step(400);
    shown(&mut ha, found);
    ha.tap(PointerKind::Mouse, "CoHost.2");
    step(400);
    shown(&mut ha, found);
    for _ in 0..2 {
        ha.tap(PointerKind::Mouse, "Close");
        ha.run(0.3);
    }
    // The room's settings in Settings → This room (round ST3; Host
    // options' rows before): each value shown.
    {
        use super::options_room::testing;
        // The footer's link, or on a phone More's item.
        if ha.ui.bounds(super::select::ROOM_SETTINGS).is_some() {
            ha.tap(PointerKind::Mouse, super::select::ROOM_SETTINGS);
        } else {
            ha.tap(PointerKind::Mouse, "More");
            ha.run(0.3);
            ha.tap(PointerKind::Mouse, "Item.rules");
        }
        ha.run(0.5);
        shown(&mut ha, found);
        for (id, by) in [
            ("room.host_leaves", 1),
            ("room.host_leaves", -1),
            ("room.when_full", 1),
            ("room.list_size", -1),
            ("room.when_full", -1),
            ("room.list_size", 1),
        ] {
            testing::step(&mut ha, env, id, by);
            step(400);
            shown(&mut ha, found);
        }
        ha.key("Escape", "Escape");
        ha.run(0.5);
    }
    // (Held to watching, Bob watched; let play, he chooses Play again.)
    bob.borrow_mut().set_intent(ddi_room::Intent::Play).unwrap();
    step(400);
    assert_eq!(
        server.borrow().state().member(ParticipantId(2)).unwrap().intent,
        ddi_room::Intent::Play
    );
    // Asking before leaving: the question as the host gets it on Back
    // (Escape there is Stay), then each case's sentence.
    ha.key("Escape", "Escape");
    shown(&mut ha, found);
    ha.key("Escape", "Escape");
    ha.run(0.3);
    {
        use crate::state::room::LeaveCost;
        let host = |match_running| LeaveCost::HostPass {
            to: "bob".into(),
            match_running,
        };
        let close = |match_running| LeaveCost::HostClose { match_running };
        checked(
            [
                host(false),
                host(true),
                close(false),
                close(true),
                LeaveCost::HostAlone,
                LeaveCost::Playing,
                LeaveCost::Picking,
                LeaveCost::CoHost,
            ]
            .iter()
            .map(|c| super::room::leave_text(c).into())
            .collect(),
            found,
        );
    }
    hb.tap(PointerKind::Mouse, "More");
    shown(&mut hb, found);
    hb.key("Escape", "Escape");
    hb.run(0.3);
    bob.borrow_mut().take_pick().unwrap();
    step(400);
    shown(&mut ha, found);
    shown(&mut hb, found);
    alice.borrow_mut().take_pick().unwrap();
    step(400);
    // Nobody choosing, its owner away, said to one who may take the pick
    // and to one who may not.
    let older = |connection, role, picker| {
        server.borrow_mut().rewrite(|s| {
            s.members.get_mut(&ParticipantId(1)).unwrap().connection = connection;
            s.members.get_mut(&ParticipantId(2)).unwrap().role = role;
            s.picking.picker = picker;
        });
    };
    use ddi_room::{Connection, Role};
    older(Connection::Disconnected, Role::CoHost, None);
    step(400);
    shown(&mut hb, found);
    older(Connection::Disconnected, Role::Member, None);
    step(400);
    shown(&mut hb, found);
    older(Connection::Connected, Role::Member, Some(ParticipantId(1)));
    step(400);
    shown(&mut ha, found);
    shown(&mut hb, found);
    // The host's resting song shown to Bob, then picked.
    let s = song();
    alice.borrow_mut().hover(Some((&s, &s.charts[0])));
    for _ in 0..8 {
        step(500);
    }
    shown(&mut hb, found);
    alice.borrow_mut().pick(&s, &s.charts[0]).unwrap();
    let first = alice.borrow().stages()[0].id;
    step(400);
    for h in [&mut ha, &mut hb] {
        shown(h, found);
        h.tap(PointerKind::Mouse, "More");
        shown(h, found);
        h.key("Escape", "Escape");
        h.run(0.3);
    }
    checked(
        [
            crate::state::online::link::LinkNotice::InviteCopied,
            crate::state::online::link::LinkNotice::LinkNotCopied,
            crate::state::online::link::LinkNotice::InviteReplaced,
            crate::state::online::link::LinkNotice::InviteNotReplaced,
            crate::state::online::link::LinkNotice::JoinedToWatch,
            crate::state::online::link::LinkNotice::WatchInviteCopied,
            // A choice the room took away (round RL4b).
            crate::state::online::link::LinkNotice::ChoiceGone { why: ddi_room::ChoiceGone::Host },
            crate::state::online::link::LinkNotice::ChoiceGone { why: ddi_room::ChoiceGone::Repeats },
            crate::state::online::link::LinkNotice::ChoiceGone { why: ddi_room::ChoiceGone::Song },
            crate::state::online::link::LinkNotice::ChoiceGone { why: ddi_room::ChoiceGone::Stage },
            // A room made without the Twitch bans it asked for (round RD).
            crate::state::online::link::LinkNotice::TwitchBansOff,
        ]
        .into_iter()
        .map(|n| {
            alice.borrow_mut().set_link_notice(Some(n));
            ha.run(0.5);
            ha.texts()
        })
        .collect::<Vec<_>>()
        .concat(),
        found,
    );
    alice.borrow_mut().set_link_notice(None);
    // Round RD2: Alice's Twitch access ends with her bans and chat on: her
    // line and its button, More's item; Bob's line about her bans.
    {
        let her = Identity::new("dev:alice");
        let me = alice.borrow().me();
        server.borrow_mut().grant_twitch(&her, &["bans"]);
        server
            .borrow_mut()
            .set_twitch(
                me,
                Some(ddi_room::TwitchSetting {
                    by: me,
                    mirror: ddi_room::TwitchMirror::Bans,
                    chat: ddi_room::TwitchChat::Emotes,
                    user_id: "1".into(),
                    login: "alice".into(),
                }),
            )
            .unwrap();
        step(400);
        server.borrow_mut().end_twitch(&her);
        step(800);
        assert!(super::room::restore_bans_shown(&alice.borrow()));
        shown(&mut ha, found);
        shown(&mut hb, found);
        ha.tap(PointerKind::Mouse, "More");
        shown(&mut ha, found);
        ha.key("Escape", "Escape");
        ha.run(0.3);
        server.borrow_mut().set_twitch(me, None).unwrap();
        step(400);
        crate::state::twitch::forget_lost_bans("Room000001");
        alice.borrow_mut().set_link_notice(None);
        bob.borrow_mut().set_link_notice(None);
    }
    // Sharing the stage's song (M5d): the upload as it goes, its failure
    // and More's retry, then the room's refusal of a share without the
    // chosen chart, then the shared song read by both.
    {
        use crate::state::online::tests::room::{prepare, upload};
        // The screen handed the uploads to its (sample) shell already.
        let _ = alice.borrow_mut().take_upload_jobs();
        alice.borrow_mut().upload_progress(first, 10.0, 40.0);
        shown(&mut ha, found);
        alice
            .borrow_mut()
            .upload_finished(first, Err(ddi_library::share::ShareError::TooLarge));
        shown(&mut ha, found);
        ha.tap(PointerKind::Mouse, "More");
        shown(&mut ha, found);
        ha.key("Escape", "Escape");
        server
            .borrow_mut()
            .authority(ddi_room::Command::SetContentStatus {
                stage: first,
                status: ddi_room::ContentStatus::Unavailable {
                    code: "digest_mismatch".into(),
                },
                share: None,
            })
            .unwrap();
        step(400);
        shown(&mut ha, found);
        shown(&mut hb, found);
        alice.borrow_mut().retry_sharing(first);
        server
            .borrow_mut()
            .authority(ddi_room::Command::SetContentStatus {
                stage: first,
                status: ddi_room::ContentStatus::Pending,
                share: None,
            })
            .unwrap();
        step(400);
        upload(&server, &mut alice.borrow_mut(), "abc12345");
        step(400);
        prepare(&mut alice.borrow_mut());
        prepare(&mut bob.borrow_mut());
        step(400);
        shown(&mut ha, found);
        shown(&mut hb, found);
    }
    // The connection's states, as Bob's row and Bob's own status say them.
    server.borrow_mut().drop_socket(ParticipantId(2));
    step(100);
    shown(&mut ha, found);
    shown(&mut hb, found);
    // The session gone (feedback round AA: a 4401 alone asks for a
    // ticket first, and only a refused one ends the link).
    server
        .borrow_mut()
        .sign_out(&ddi_room::Identity::new("dev:alice"));
    server.borrow_mut().fault(
        ParticipantId(1),
        Fault::Close(ddi_room::online::close::SIGN_IN_AGAIN),
    );
    step(100);
    shown(&mut ha, found);
    ha.tap(PointerKind::Mouse, "More");
    shown(&mut ha, found);
    ha.key("Escape", "Escape");
    // Round P1b: Bob's room opened on another device (4429): the notice,
    // then More's Use this device, which joins again.
    server.borrow_mut().fault(
        ParticipantId(2),
        Fault::Close(ddi_room::online::close::OPENED_ELSEWHERE),
    );
    step(400);
    hb.run(0.3);
    assert_eq!(super::test_kit::top(&hb), super::room::OPENED_ELSEWHERE);
    shown(&mut hb, found);
    hb.tap(PointerKind::Mouse, "Cancel");
    hb.run(0.3);
    hb.tap(PointerKind::Mouse, "More");
    shown(&mut hb, found);
    hb.tap(PointerKind::Mouse, &format!("Item.{}", super::room::MORE_USE_HERE));
    step(1_000);
    assert_eq!(bob.borrow().link_state(), ddi_room::LinkState::Connected);
    server.borrow_mut().fault(
        ParticipantId(2),
        Fault::Close(ddi_room::online::close::ROOM_CLOSED),
    );
    step(1_000);
    hb.run(0.3);
    // Round BM: the room closed is a notice whose OK goes home.
    assert_eq!(super::test_kit::top(&hb), super::room::ENDED);
    shown(&mut hb, found);
    // Feedback round AA: a room's address opened by someone never in it,
    // signed out (the notice, More), then signed in and no member; and
    // Join room given a room's address.
    {
        let eve_id = Identity::new("dev:eve");
        server.borrow_mut().sign_out(&eve_id);
        let eve_online = person(&server, "eve");
        let eve = Rc::new(std::cell::RefCell::new(client(
            &server,
            eve_online.clone(),
            "eve",
            1_000,
        )));
        let mut he = harness();
        he.push(sample::room_screen(env, eve.clone()));
        for _ in 0..2 {
            tick(&clock, &mut [&mut eve.borrow_mut()], 400);
            shown(&mut he, found);
        }
        assert_eq!(super::test_kit::top(&he), super::room::NEVER_IN);
        // Its Sign in (its OK would leave for the home).
        he.tap(PointerKind::Mouse, super::room::ENDED_ACTION);
        he.run(0.3);
        server.borrow_mut().sign_in(&eve_id);
        eve_online
            .borrow_mut()
            .returned(crate::state::online::Dest::Room("Room000001".into()));
        for _ in 0..3 {
            tick(&clock, &mut [&mut eve.borrow_mut()], 400);
            shown(&mut he, found);
        }
        assert_eq!(eve.borrow().link_state(), ddi_room::LinkState::NotAMember);
        checked(
            vec![
                ddi_l10n::msg::room::invite_room_address().into(),
                ddi_l10n::msg::room::status_alone_invite().into(),
            ],
            found,
        );
    }
    // Revision 18 (round TW1): Fay kicked (her notice and More) and Gus
    // not let in (his notice); the others' line, Moderate and Kick (walked
    // in `room_tests`' Moderate test) and the invite page's word for a
    // join refused so.
    {
        let mut kept = Vec::new();
        for who in ["fay", "gus"] {
            server
                .borrow_mut()
                .join(Identity::new(format!("dev:{who}")), who, ddi_room::Intent::Play)
                .unwrap();
            let online = person(&server, who);
            let room = Rc::new(std::cell::RefCell::new(client(&server, online, who, 1_000)));
            let mut h = harness();
            h.push(sample::room_screen(env, room.clone()));
            kept.push((room, h));
        }
        for _ in 0..3 {
            step(400);
            for (room, h) in kept.iter_mut() {
                tick(&clock, &mut [&mut room.borrow_mut()], 100);
                h.run(0.3);
            }
        }
        let fay = server
            .borrow()
            .state()
            .member_by_identity(&Identity::new("dev:fay"))
            .unwrap()
            .id;
        let gus = server
            .borrow()
            .state()
            .member_by_identity(&Identity::new("dev:gus"))
            .unwrap()
            .id;
        // (Alice's link ended above: the close codes stand for the kick.)
        server.borrow_mut().fault(fay, Fault::Close(ddi_room::online::close::KICKED));
        server.borrow_mut().fault(gus, Fault::Close(ddi_room::online::close::NOT_ADMITTED));
        for _ in 0..3 {
            step(400);
            for (room, h) in kept.iter_mut() {
                tick(&clock, &mut [&mut room.borrow_mut()], 100);
                h.run(0.3);
            }
        }
        shown(&mut ha, found);
        for (room, h) in kept.iter_mut() {
            assert!(
                matches!(
                    room.borrow().link_state(),
                    ddi_room::LinkState::Kicked | ddi_room::LinkState::NotAdmitted
                ),
                "{:?}",
                room.borrow().link_state()
            );
            assert_eq!(super::test_kit::top(h), super::room::REMOVED);
            shown(h, found);
            h.tap(PointerKind::Mouse, super::room::ENDED_OK);
            h.run(0.3);
        }
        checked(
            vec![
                super::online::invite_problem(&crate::state::online::api::Problem {
                    status: 403,
                    code: "not_admitted".into(),
                })
                .into(),
                ddi_l10n::msg::room::kicked_someone(ddi_l10n::UiText::data("a"), ddi_l10n::UiText::data("b")).into(),
                ddi_l10n::msg::room::moderate(0).into(),
                ddi_l10n::msg::room::moderate(1).into(),
                ddi_l10n::msg::room::kick().into(),
            ],
            found,
        );
    }
    // Round D1's sentences: why a room could not be made (the operator's
    // switches and caps, another reason), a room its operator closed (a
    // member's status line, an audience seat's), an account's joins.
    checked(
        ["new_rooms_paused", "server_busy", "too_many_rooms", "room_name"]
            .into_iter()
            .map(|code| super::online_home::create_problem(code).into())
            .chain([
                ddi_l10n::msg::room::closed_by_operator().into(),
                super::audience::seat_end_text(&crate::state::room::SeatEnd::ClosedByOperator).into(),
                super::online::invite_problem(&crate::state::online::api::Problem {
                    status: 503,
                    code: crate::state::online::api::BUSY_ACCOUNT.into(),
                })
                .into(),
            ])
            .collect(),
        found,
    );
}

/// The audience (plan `multiplayer-audience`): an audience
/// link's page and the member bound's offer, each refusal, the audience's
/// own page through its states, and a room's count and Host options'
/// row.
fn audience_walk(env: &Env, harness: &dyn Fn() -> Harness, found: &mut BTreeSet<String>) {
    use super::audience::AudienceScreen;
    use super::online::{OnlinePage, OnlineScreen};
    use crate::state::audience::tests::{AUDIENCE_LINK, arrive, room, run};
    use crate::state::online::Platform;
    use crate::state::online::tests::room::{client, person};
    use crate::state::online::tests::{INVITE, ME, err, ok, rig};
    use ddi_room::{ManualClock, RoomPolicy};
    let quiet = || -> super::online::OnlineShell { Rc::new(|_, _| {}) };
    let previews = [
        ok(
            r#"{"room_id":"Room000001","room_name":"After Hours","host_display_name":"Alice","phase":"stage","admission":"open","kind":"audience","members":12,"audience":true,"audience_count":132}"#,
        ),
        ok(
            r#"{"room_id":"Room000001","room_name":"After Hours","host_display_name":"Alice","phase":"lobby","admission":"full","members":384,"audience":true}"#,
        ),
        err(409, "audience_full"),
        err(403, "audience_closed"),
        err(409, "too_many_seats"),
        err(404, "audience_link_unknown"),
        err(404, "no_audience"),
    ];
    for (signed_in, preview) in [false, true]
        .into_iter()
        .flat_map(|s| previews.iter().cloned().map(move |p| (s, p)))
    {
        let p = std::cell::RefCell::new(preview);
        let r = rig(
            Platform::Web,
            Box::new(move |req| match req.path.as_str() {
                "/me" if signed_in => ok(ME),
                "/me" => err(401, "signed_out"),
                _ => p.borrow_mut().take(),
            }),
        );
        let mut h = harness();
        h.push(OnlineScreen::new(
            env.clone(),
            r.online.clone(),
            OnlinePage::Invite(INVITE.into()),
            quiet(),
        ));
        shown(&mut h, found);
    }
    // A member join refused at the bound, the audience offered.
    let r = rig(
        Platform::Web,
        Box::new(|req| match req.path.as_str() {
            "/me" => ok(ME),
            p if p.starts_with("/invites/") => ok(
                r#"{"room_id":"Room000001","room_name":"After Hours","host_display_name":"Alice","phase":"lobby","admission":"open","members":383}"#,
            ),
            _ => Some(crate::state::online::api::ApiResponse {
                status: 409,
                body: r#"{"error":"room_full","audience":true}"#.into(),
                session: None,
            }),
        }),
    );
    let mut h = harness();
    h.push(OnlineScreen::new(
        env.clone(),
        r.online.clone(),
        OnlinePage::Invite(INVITE.into()),
        quiet(),
    ));
    h.run(0.3);
    r.online.borrow_mut().join_invite();
    shown(&mut h, found);
    // The audience's page: watching, then the room's states, closed and
    // ended; a room member's count and Host options.
    let clock = ManualClock::new(5_000);
    let server = room(&clock, RoomPolicy::default().with_live().with_audience());
    let alice = Rc::new(std::cell::RefCell::new(client(
        &server,
        person(&server, "alice"),
        "alice",
        5_000,
    )));
    let carol = Rc::new(std::cell::RefCell::new(
        arrive(&server, "carol", AUDIENCE_LINK, 5_000).unwrap(),
    ));
    let step = |ms: u64| {
        run(
            &clock,
            &server,
            &mut [&mut alice.borrow_mut()],
            &mut [&mut carol.borrow_mut()],
            ms,
        )
    };
    let mut h = harness();
    h.push(AudienceScreen::new(env.clone(), carol.clone(), Rc::new(|_, _| {})));
    shown(&mut h, found);
    step(6_000);
    shown(&mut h, found);
    let mut ha = harness();
    ha.push(sample::room_screen(env, alice.clone()));
    shown(&mut ha, found);
    // The audience's card in Settings → This room (round ST3; Host
    // options' row before), opened over the room.
    ha.push(sample::room_settings_screen(env, alice.clone()));
    shown(&mut ha, found);
    let audience = super::options_room::card_of(env, "room.audience");
    ha.tap(PointerKind::Mouse, &format!("{audience}.Button0"));
    step(3_000);
    shown(&mut ha, found);
    shown(&mut h, found);
    // Opened again; the room ends under a newcomer's page.
    let audience = super::options_room::card_of(env, "room.audience");
    ha.tap(PointerKind::Mouse, &format!("{audience}.Button0"));
    step(1_000);
    let dan = Rc::new(std::cell::RefCell::new(
        arrive(&server, "dan", AUDIENCE_LINK, ddi_room::Clock::now(&clock).0).unwrap(),
    ));
    let mut hd = harness();
    hd.push(AudienceScreen::new(env.clone(), dan.clone(), Rc::new(|_, _| {})));
    run(&clock, &server, &mut [], &mut [&mut dan.borrow_mut()], 2_000);
    shown(&mut hd, found);
    server
        .borrow_mut()
        .rewrite(|s| s.closed = Some(ddi_room::Closure::HostLeft));
    run(&clock, &server, &mut [], &mut [&mut dan.borrow_mut()], 2_000);
    shown(&mut hd, found);
    // Round D3: a room's match of two stages watched from the page: the
    // song picked, the last stage's standings and the players' part, the
    // match's result on top after the last stage.
    use crate::state::audience::tests::{play_stage, two_stages};
    let clock = ManualClock::new(5_000);
    let server = room(&clock, RoomPolicy::default().with_live().with_audience());
    let mut alice = client(&server, person(&server, "alice"), "alice", 5_000);
    let mut bob = client(&server, person(&server, "bob"), "bob", 5_000);
    let erin = Rc::new(std::cell::RefCell::new(
        arrive(&server, "erin", AUDIENCE_LINK, 5_000).unwrap(),
    ));
    let mut he = harness();
    he.push(AudienceScreen::new(env.clone(), erin.clone(), Rc::new(|_, _| {})));
    run(&clock, &server, &mut [&mut alice, &mut bob], &mut [&mut erin.borrow_mut()], 1_000);
    two_stages(&mut alice);
    for (n, share) in [(1, "share001"), (2, "share002")] {
        play_stage(
            &clock,
            &server,
            [&mut alice, &mut bob],
            &mut [&mut erin.borrow_mut()],
            n,
            share,
        );
        run(&clock, &server, &mut [&mut alice, &mut bob], &mut [&mut erin.borrow_mut()], 2_000);
        shown(&mut he, found);
        he.tap(PointerKind::Mouse, "Tab.Players");
        shown(&mut he, found);
    }
}

/// Desktop's Find songs page (`super::find_songs`) at each of its
/// states: no source, This computer alone with no folder, two sources
/// with folders and results, a fetch running, each problem with its
/// details, each note.
fn find_walk(env: &Env, harness: &dyn Fn() -> Harness, found: &mut BTreeSet<String>) {
    use super::find_songs::*;
    struct Fixed(FindView);
    impl FindModel for Fixed {
        fn version(&self) -> u64 {
            0
        }
        fn view(&self) -> FindView {
            self.0.clone()
        }
        fn press(&mut self, _: FindPress, _: &mut crate::screen::Cx) {}
        fn typed(&mut self, _: String) {}
        fn tick(&mut self, _: &mut crate::screen::Cx) {}
        fn leave(&mut self, _: &mut crate::screen::Cx) {}
    }
    let this = SourceView {
        id: "this-computer".into(),
        name: SourceName::ThisComputer,
        problem: None,
    };
    let plugin = SourceView {
        id: "example".into(),
        name: SourceName::Plugin("Example Songs".into()),
        problem: Some(Problem::OffForTheRun),
    };
    let result = |n: usize, in_library: bool| ResultView {
        id: format!("item-{n}"),
        title: format!("Generated Song {n}"),
        tags: vec![
            ddi_l10n::UiText::data("Test Artist").into(),
            ddi_l10n::UiText::data("Pack A").into(),
            chart_tag("dance-single", Some(5)),
            chart_tag("pump-double", None),
            chart_tag("their-own", Some(3)),
        ],
        in_library,
        reach: Reach::Keep,
        room: RoomOffer::None,
    };
    let played = |n: usize, state: PlayedState| PlayedView {
        title: format!("Played Song {n}"),
        artist: "Test Artist".into(),
        chart: super::prompt::chart_line(
            ddi_chart::Difficulty::Hard,
            5,
            &String::from(super::data::style_name("dance-single", "dance-single")),
        ),
        best: Some("1234567 AA".into()),
        when: "2026-11-27 14:03".into(),
        state,
        ..PlayedView::default()
    };
    let full = FindView {
        sources: vec![this.clone(), plugin.clone()],
        folders: Some(vec!["/Users/me/Songs".into()]),
        // What the player typed is shown as typed, never wrapped as data.
        query: String::new(),
        searched: true,
        results: vec![result(1, false), result(2, true)],
        total: Some(12),
        more: true,
        ..FindView::default()
    };
    let problems = [
        Problem::Busy,
        Problem::InvalidInput,
        Problem::Unsupported,
        Problem::NotFound,
        Problem::Refused,
        Problem::RateLimited,
        Problem::Unreachable,
        Problem::TooLarge,
        Problem::Unreadable,
        Problem::Changed,
        Problem::Failed,
        Problem::Crashed,
        Problem::TimedOut,
        Problem::Misbehaved,
        Problem::NotStarted,
        Problem::NeedsNewerGame,
        Problem::TooOld,
        Problem::OffForTheRun,
        Problem::ProgramChanged,
        Problem::SwitchedOff,
        Problem::Stopped,
        Problem::ImportFailed,
        Problem::InSearchedFolder,
        Problem::PlayOnly,
        Problem::NotForKeeping,
    ];
    let mut views = vec![
        FindView::default(),
        FindView {
            sources: vec![this.clone()],
            folders: Some(Vec::new()),
            ..FindView::default()
        },
        FindView {
            sources: vec![this.clone()],
            folders: Some(vec!["/songs".into()]),
            searched: true,
            ..FindView::default()
        },
        full.clone(),
        FindView {
            chosen: 1,
            folders: None,
            ..full.clone()
        },
        FindView {
            busy: Some(Busy::Searching),
            ..full.clone()
        },
        FindView {
            note: Some(Note::Imported {
                songs: 3,
                unchanged: 0,
            }),
            ..full.clone()
        },
        FindView {
            note: Some(Note::Imported {
                songs: 2,
                unchanged: 1,
            }),
            ..full.clone()
        },
        FindView {
            note: Some(Note::Imported {
                songs: 0,
                unchanged: 2,
            }),
            ..full.clone()
        },
        // A source reached by a work's address alone (the field empty,
        // its hint shown: what is typed is the player's).
        FindView {
            address: Some(String::new()),
            no_search: true,
            busy: Some(Busy::Fetching {
                title: "https://example.invalid/work".into(),
                step: Some(Step::Saving),
                done: None,
                total: None,
            }),
            ..full.clone()
        },
        FindView {
            note: Some(Note::Partial),
            ..full.clone()
        },
        FindView {
            busy: Some(Busy::Importing {
                title: "Generated Song 1".into(),
            }),
            ..full.clone()
        },
        // How far each may go: Import, or why not.
        FindView {
            results: [Reach::Keep, Reach::Rooms, Reach::Play]
                .into_iter()
                .enumerate()
                .map(|(n, reach)| ResultView {
                    reach,
                    ..result(n, false)
                })
                .collect(),
            ..full.clone()
        },
        // Opened from an online room (stage 3): Add to room, or why not.
        FindView {
            room: true,
            results: [
                (RoomOffer::Add, Reach::Keep),
                (RoomOffer::InRoom, Reach::Keep),
                (RoomOffer::Add, Reach::Rooms),
                (RoomOffer::NotForRooms, Reach::Play),
            ]
            .into_iter()
            .enumerate()
            .map(|(n, (room, reach))| ResultView {
                room,
                reach,
                ..result(n, false)
            })
            .collect(),
            note: Some(Note::AddedToRoom { songs: 2 }),
            ..full.clone()
        },
        FindView {
            room: true,
            note: Some(Note::AddedToRoom { songs: 1 }),
            ..full.clone()
        },
        // This computer's import in place, a song fetched again changed.
        FindView {
            note: Some(Note::AddedFolder {
                folder: "Pack A".into(),
            }),
            ..full.clone()
        },
        FindView {
            note: Some(Note::InFolders {
                folder: "Songs".into(),
            }),
            ..full.clone()
        },
        FindView {
            note: Some(Note::Changed),
            ..full.clone()
        },
        // The play history still being read.
        FindView {
            played_reading: true,
            ..full.clone()
        },
        // Songs played before: the chosen source's (more than are shown,
        // more than are listed), then sources not on, each way.
        FindView {
            played: vec![
                PlayedSection {
                    id: "this-computer".into(),
                    source: SourceName::ThisComputer,
                    chosen: true,
                    rows: (0..7).map(|n| played(n, PlayedState::Ready)).collect(),
                    unlisted: 3,
                },
                PlayedSection {
                    id: "example".into(),
                    source: SourceName::Plugin("Example Songs".into()),
                    chosen: false,
                    rows: vec![played(1, PlayedState::SourceOff)],
                    unlisted: 1,
                },
                PlayedSection {
                    id: "gone-plugin".into(),
                    source: SourceName::Plugin("gone-plugin".into()),
                    chosen: false,
                    rows: vec![played(2, PlayedState::NotInstalled)],
                    unlisted: 0,
                },
            ],
            ..full.clone()
        },
        FindView {
            played: vec![
                PlayedSection {
                    id: "example".into(),
                    source: SourceName::Plugin("Example Songs".into()),
                    chosen: true,
                    rows: vec![
                        played(1, PlayedState::Gone),
                        PlayedView {
                            best: None,
                            artist: String::new(),
                            ..played(2, PlayedState::Ready)
                        },
                    ],
                    unlisted: 0,
                },
                PlayedSection {
                    id: "this-computer".into(),
                    source: SourceName::ThisComputer,
                    chosen: false,
                    rows: vec![played(3, PlayedState::SourceOff)],
                    unlisted: 0,
                },
            ],
            chosen: 1,
            folders: None,
            ..full.clone()
        },
        // From a room: Add to room on a played song, in the room, or why
        // it may not go to rooms.
        FindView {
            room: true,
            played: vec![PlayedSection {
                id: "this-computer".into(),
                source: SourceName::ThisComputer,
                chosen: true,
                rows: vec![
                    PlayedView {
                        room: RoomOffer::Add,
                        ..played(1, PlayedState::Ready)
                    },
                    PlayedView {
                        room: RoomOffer::InRoom,
                        ..played(2, PlayedState::Ready)
                    },
                    PlayedView {
                        room: RoomOffer::NotForRooms,
                        reach: Reach::Play,
                        ..played(3, PlayedState::Ready)
                    },
                ],
                unlisted: 0,
            }],
            ..full.clone()
        },
    ];
    for step in [
        None,
        Some(Step::Resolving),
        Some(Step::Searching),
        Some(Step::Downloading),
        Some(Step::Reading),
        Some(Step::Converting),
        Some(Step::ConvertingMusic),
        Some(Step::WorkingOutTiming),
        Some(Step::MakingPictures),
        Some(Step::Checking),
        Some(Step::ComparingCharts),
        Some(Step::Saving),
    ] {
        views.push(FindView {
            busy: Some(Busy::Fetching {
                title: "Generated Song 1".into(),
                step,
                done: Some(3),
                total: Some(10),
            }),
            ..full.clone()
        });
    }
    // Many things, in percent.
    views.push(FindView {
        busy: Some(Busy::Fetching {
            title: "Generated Song 1".into(),
            step: Some(Step::Downloading),
            done: Some(30),
            total: Some(100),
        }),
        ..full.clone()
    });
    for p in problems {
        views.push(FindView {
            problem: Some(p),
            details: Some("exit status 101".into()),
            ..full.clone()
        });
    }
    for view in views {
        let mut texts = Vec::new();
        block_texts(&doc(&view).blocks, &mut texts);
        checked(texts, found);
        let mut h = harness();
        h.push(screen(
            env.clone(),
            Rc::new(std::cell::RefCell::new(Fixed(view))),
        ));
        shown(&mut h, found);
    }
}

/// Every chooser Options opens (`super::options_choosers`, stage 5), on
/// each platform, its stills still to come and, for the Arrows, one in.
fn chooser_walk(
    env: &Env,
    harness: &dyn Fn() -> Harness,
    size: [f32; 2],
    found: &mut BTreeSet<String>,
) {
    for platform in [Platform::Web, Platform::Desktop] {
        let world = World {
            platform,
            noteskins: vec![
                ("bundled:Delta".into(), "Delta".into()),
                ("folder:x".into(), "Mine".into()),
                ("pump/cmd".into(), "cmd".into()),
            ],
            ..World::default()
        };
        let model = OptionsModel::new(Settings::default(), world);
        for id in [
            "noteskin",
            "pump_noteskin",
            "skin.Colors",
            "bg_brightness",
            "at_once",
            "cut",
            "no_holds",
            "ddi.words",
            "touch_controls",
            "appearance",
            "lane_cover",
            "cursor_style",
            "generated_background",
            "generated_palette",
        ] {
            let spec = super::options_choosers::spec(&model, id);
            let spec = spec.unwrap_or_else(|| panic!("{id}'s chooser"));
            walk_chooser(env, harness, size, spec, found);
        }
        // The interim chooser of words (round ST2): a row without
        // pictures, its choices as tiles of words, and a long list's.
        for id in ["field_place", "speed_source"] {
            let spec = super::options_choosers::words(&model, id);
            let spec = spec.unwrap_or_else(|| panic!("{id}'s chooser of words"));
            walk_chooser(env, harness, size, spec, found);
        }
        // Round ST4: every On/Off row's chooser (its lines under its two
        // tiles) and every dial (its sentence at a few values).
        use super::options_choosers::Entry;
        let d = model.data_at(crate::state::settings::Level::Advanced);
        let ids: Vec<String> = d
            .sections
            .iter()
            .flat_map(|s| &s.options)
            .filter(|o| o.also.is_none())
            .map(|o| o.id.clone())
            .collect();
        for id in &ids {
            match super::options_choosers::entry(&model, id) {
                Some(Entry::Tiles(spec)) if super::options_choosers::switch_art(&model, id).is_some() => {
                    walk_chooser(env, harness, size, spec, found);
                }
                Some(Entry::Dial(spec)) => {
                    let n = spec.values.len();
                    for value in [0, n / 2, n - 1] {
                        let spec = super::dial::DialSpec {
                            chosen: value,
                            ..spec.clone()
                        };
                        walk_dial(env, harness, size, spec, found);
                    }
                }
                _ => {}
            }
        }
    }
}

/// Round ST5: every Explained chooser, every new chooser of pictures and
/// every card's lists and actions, in the fullest worlds (both shells,
/// under DDI and StepMania's rules), and a room's own rules.
fn explained_walk(
    env: &Env,
    harness: &dyn Fn() -> Harness,
    size: [f32; 2],
    found: &mut BTreeSet<String>,
) {
    use super::options_choosers::{Entry, Kind, entry, kind};
    let mut seen = BTreeSet::new();
    for m in super::options_levels::tests::fullest() {
        let d = m.data_at(crate::state::settings::Level::Advanced);
        for o in d.sections.iter().flat_map(|s| &s.options) {
            if o.also.is_some() || !seen.insert(o.id.clone()) {
                continue;
            }
            if matches!(kind(&m, &o.id), Some(Kind::Explained | Kind::Pictures)) {
                if let Some(Entry::Tiles(spec)) = entry(&m, &o.id) {
                    walk_chooser(env, harness, size, spec, found);
                }
            } else if let Some(spec) = super::options_things::spec(o) {
                walk_chooser(env, harness, size, spec, found);
            }
        }
    }
    assert!(seen.contains("ddi.difficulty") && seen.contains("host.points"));
}

/// A dial of `spec` over a harness, its texts checked (round ST4).
fn walk_dial(
    env: &Env,
    harness: &dyn Fn() -> Harness,
    size: [f32; 2],
    spec: super::dial::DialSpec,
    found: &mut BTreeSet<String>,
) {
    use super::chooser::Area;
    use super::dial::{DialDialog, DialHost};
    let host = DialHost {
        pick: Rc::new(|_, _, _| {}),
        hear: None,
        act: None,
    };
    let [w, h] = size;
    let area = Area {
        screen: size,
        zoom: 1.0,
        panel: [16.0, 80.0, w - 32.0, h - 120.0],
        upright: false,
    };
    let mut hh = harness();
    hh.push(DialDialog::new(env.clone(), spec, area, host));
    shown(&mut hh, found);
}

/// A chooser of `spec` over a harness, its texts checked.
fn walk_chooser(
    env: &Env,
    harness: &dyn Fn() -> Harness,
    size: [f32; 2],
    spec: super::chooser::Spec,
    found: &mut BTreeSet<String>,
) {
    use super::chooser::{Area, ChooserDialog, Host};
    let host = Host {
        pick: Rc::new(|_, _, _| {}),
        respec: Rc::new(|| None),
        sound: None,
        clock: None,
    };
    let [w, h] = size;
    let area = Area {
        screen: size,
        zoom: 1.0,
        panel: [16.0, 80.0, w - 32.0, h - 120.0],
        upright: false,
    };
    let mut hh = harness();
    hh.push(ChooserDialog::new(env.clone(), spec, area, host));
    shown(&mut hh, found);
}

fn walk() -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let env = env();
    for (size, design) in [([1280.0, 720.0], DESIGN), ([844.0, 390.0], COMPACT)] {
        let harness = || Harness::new(design, size, 1.0, TextMode::Own);
        for desktop in [false, true] {
            let mut h = harness();
            h.push(sample::start_screen(&env, desktop));
            shown(&mut h, &mut found);
        }
        let mut h = harness();
        h.push(sample::select_screen(&env, None));
        shown(&mut h, &mut found);
        select_walk(&env, &harness, &mut found);
        room_walk(&env, &harness, &mut found);
        online_walk(&env, &harness, &mut found);
        audience_walk(&env, &harness, &mut found);
        find_walk(&env, &harness, &mut found);
        for texts in super::history::tests::walk(&env, &harness) {
            checked(texts, &mut found);
        }
        // The prompt's steps, as the shells hand them in: the loading
        // screen's own word is an identifier, never shown; an error's
        // explanation is still the loader's.
        use ddi_l10n::{UiText, msg};
        for (step, platform) in [
            (PromptStep::Ready, Platform::Web),
            (PromptStep::Loading, Platform::Web),
            (PromptStep::Interrupted, Platform::Web),
            (PromptStep::Interrupted, Platform::Desktop),
            (
                PromptStep::Access {
                    folder: "Pack".into(),
                    refused: Some(msg::prompt::access_refused().into()),
                },
                Platform::Web,
            ),
            (
                PromptStep::Error(msg::prompt::song_failed(UiText::data("no music file")).into()),
                Platform::Desktop,
            ),
            (
                PromptStep::Error(msg::prompt::no_chart(3).into()),
                Platform::Web,
            ),
        ] {
            let mut h = harness();
            let mut env = env.clone();
            env.platform = platform;
            h.push(sample::prompt_screen(&env, step));
            shown(&mut h, &mut found);
        }
        for texts in super::sound_check::tests::walk(&env, &harness) {
            checked(texts, &mut found);
        }
        let mut h = harness();
        h.push(sample::results_screen(&env));
        shown(&mut h, &mut found);
        let mut h = harness();
        h.push(sample::options_screen(&env, None));
        shown(&mut h, &mut found);
        // Settings' home (round ST1): what its find field finds, and its
        // one line where it finds nothing (typed as the web's field
        // mirrors it); then a section from it.
        let mut h = Harness::new(design, size, 1.0, TextMode::Mirror);
        h.push(sample::options_screen(&env, None));
        h.run(0.3);
        h.key("Slash", "/");
        // What is typed is the player's, in the field: not checked.
        for typed in ["e", "eqxz"] {
            let n = typed.encode_utf16().count();
            h.sync(typed, [n, n], None);
            h.run(0.5);
            checked(h.texts().into_iter().filter(|t| t != typed).collect(), &mut found);
        }
        h.tap(PointerKind::Mouse, "FindClear");
        h.run(0.1);
        h.key("ArrowDown", "ArrowDown");
        h.key("Enter", "Enter");
        shown(&mut h, &mut found);
        // Every section's cards (round ST2), then the Preview over them.
        for _ in 1..sample::options(0).sections.len() {
            h.key("Tab", "Tab");
            shown(&mut h, &mut found);
        }
        h.key("KeyP", "p");
        shown(&mut h, &mut found);
        chooser_walk(&env, &harness, size, &mut found);
        explained_walk(&env, &harness, size, &mut found);
        let mut h = harness();
        h.push(sample::calibration_screen(&env));
        shown(&mut h, &mut found);
        let mut h = harness();
        h.push(sample::studio_screen(&env));
        shown(&mut h, &mut found);
        let mut h = harness();
        h.push(sample::studio_marked_screen(&env));
        shown(&mut h, &mut found);
        for words in [
            ddi_l10n::UiText::data("One hundred combo!"),
            ddi_l10n::msg::studio::stage_said(super::studio::name(
                ddi_library::announcer::Line::Cheer,
            )),
        ] {
            let mut h = harness();
            stage_frame(&mut h, &env, words);
            shown(&mut h, &mut found);
        }
        for count in [1, 7] {
            let mut h = harness();
            h.push(folders_offer(&env, count));
            shown(&mut h, &mut found);
        }
        for platform in [Platform::Web, Platform::Desktop] {
            let mut env = env.clone();
            env.platform = platform;
            let mut h = harness();
            h.push(sample::credits_screen(&env, &credits::sample()));
            shown(&mut h, &mut found);
            // The experimental settings (stage 4), as stored.
            let mut h = harness();
            h.push(super::experimental::screen(
                &env,
                super::experimental::stored(),
                Rc::new(|_| {}),
                None,
                None,
            ));
            shown(&mut h, &mut found);
            let mut h = harness();
            let view = super::data::ImportView::default();
            h.push(ImportDialog::new(
                env.clone(),
                Rc::new(std::cell::RefCell::new(view)),
                None,
            ));
            shown(&mut h, &mut found);
            let pack = PackEntry {
                name: Some("Pack".into()),
                removable: true,
                rereadable: true,
                banner: None,
            };
            for what in [
                Manage::Pack {
                    pack: pack.clone(),
                    songs: 3,
                },
                Manage::Song {
                    id: "s".into(),
                    title: "Song".into(),
                    pack: pack.clone(),
                    songs: 3,
                },
                Manage::Unreadable { count: 2 },
            ] {
                let mut h = harness();
                h.push(ManageDialog::new(env.clone(), what, None, false));
                shown(&mut h, &mut found);
            }
            editor_walk(&env, &harness, platform == Platform::Web, &mut found);
        }
        // The number forms, each kind, their fields named as their
        // callers name them.
        for format in [
            NumberFormat::Scalar,
            NumberFormat::Pair("/"),
            NumberFormat::Speed,
            NumberFormat::DisplayBpm,
        ] {
            let mut numbers = Numbers::scalar(1.5, 0.5, 0.0, 10.0);
            if !matches!(format, NumberFormat::Scalar) {
                numbers.fields.push(Number::new(
                    |v| ddi_l10n::UiText::data(format!("Second: {v}")),
                    2.0,
                    1.0,
                    0.0,
                    10.0,
                ));
            }
            numbers.format = format;
            numbers.remove = matches!(format, NumberFormat::DisplayBpm);
            let mut h = harness();
            h.push(NumberDialog::new(
                env.clone(),
                &ddi_l10n::UiText::data("Title"),
                numbers,
                Rc::new(|_, _| Ok(())),
            ));
            shown(&mut h, &mut found);
        }
        // The announcer studio's Add a combo line….
        let mut h = harness();
        h.push(super::studio::combo_dialog(
            env.clone(),
            Rc::new(|_, _| true),
        ));
        shown(&mut h, &mut found);
        // A controller's Details (round PC), in each of its states, its
        // Copy pressed too.
        use super::options_pad_details::{PadDetails, dialog};
        use crate::controller_hints::{MappingFrom, PadFacts};
        for (id, standard, connected, facts) in [
            (
                "Xbox Wireless Controller (STANDARD GAMEPAD Vendor: 045e Product: 0b13)",
                true,
                1,
                Some(PadFacts {
                    mapping: MappingFrom::Browser,
                    buttons: Some(17),
                    axes: Some(4),
                }),
            ),
            (
                "Dance pad (Vendor: 0b43 Product: 0003)",
                false,
                2,
                Some(PadFacts {
                    mapping: MappingFrom::Unmapped,
                    buttons: None,
                    axes: None,
                }),
            ),
            ("xinput", true, 0, None),
            ("8Bitdo SF30 Pro", false, 0, None),
        ] {
            for mapping in [MappingFrom::Browser, MappingFrom::Sdl, MappingFrom::Driver] {
                let details = PadDetails {
                    name: crate::controller_hints::pad_name(&ddi_engine::ConnectedPad {
                        vendor_product: None,
                        id: id.into(),
                        index: 0,
                        standard,
                    }),
                    pad: ddi_engine::ConnectedPad {
                        vendor_product: None,
                        id: id.into(),
                        index: 0,
                        standard,
                    },
                    connected,
                    facts: facts.clone().map(|f| PadFacts {
                        mapping: if f.mapping == MappingFrom::Unmapped {
                            f.mapping
                        } else {
                            mapping
                        },
                        ..f
                    }),
                };
                let mut h = harness();
                h.push(dialog(env.clone(), details));
                shown(&mut h, &mut found);
                h.tap(crate::PointerKind::Mouse, "Copy");
                h.answer_copy(true);
                shown(&mut h, &mut found);
            }
        }
        // Troubleshooting's Diagnostics, on each shell, everything known
        // and nothing, its Copy pressed too.
        {
            use super::options_diagnostics::{Report, dialog};
            use ddi_platform::diagnostics::{AudioFacts, Delay, Facts, Graphics, Shell};
            let full = |shell, delay| Facts {
                shell,
                version: "0.1.0".into(),
                profile: Some("desktop".into()),
                system: Some("macOS 26.1".into()),
                architecture: Some("aarch64".into()),
                browser: Some("Firefox 146".into()),
                graphics: Some(Graphics::Metal),
                audio: AudioFacts {
                    rate_hz: Some(48_000),
                    channels: Some(2),
                    output_latency_ms: Some(10.7),
                    delay: Some(delay),
                },
                refresh_hz: Some(120.0),
            };
            let core_audio = Delay::CoreAudio {
                buffer_ms: 5.8,
                safety_ms: 1.6,
                device_ms: 2.0,
                taken_off_ms: 9.4,
            };
            let whole = Delay::Whole {
                output_ms: 10.7,
                taken_off_ms: 10.7,
            };
            let web = Delay::Web {
                base_ms: 5.3,
                output_ms: 16.0,
                taken_off_ms: 17.0,
            };
            for facts in [
                full(Shell::Desktop, core_audio),
                full(Shell::Desktop, whole),
                full(Shell::Desktop, Delay::Unmeasured),
                full(Shell::Web, web),
                Facts::default(),
            ] {
                let report = Report {
                    facts,
                    audio_offset_ms: 12.0,
                    visual_offset_ms: -3.0,
                    gamepads: 1,
                    other_pads: 1,
                };
                let mut h = harness();
                h.push(dialog(env.clone(), report));
                shown(&mut h, &mut found);
                // Copied, then pressed again and refused.
                h.tap(crate::PointerKind::Mouse, "Copy");
                h.answer_copy(true);
                shown(&mut h, &mut found);
                h.tap(crate::PointerKind::Mouse, "Copy");
                h.answer_copy(false);
                shown(&mut h, &mut found);
            }
        }
    }
    // Options' rows on each shell, every value of each, and the
    // confirmations.
    for platform in [Platform::Web, Platform::Desktop] {
        let world = World {
            platform,
            pads_supported: true,
            sample: Sample::Ready,
            plays: 3,
            folders: (platform == Platform::Desktop).then(|| vec!["/Songs".into()]),
            noteskins: vec![("folder:x".into(), "X".into())],
            ..World::default()
        };
        let settings = Settings {
            noteskin: Some("folder:x".into()),
            // Changed at Advanced: Notes counts them at Basic.
            transform: ddi_engine::TransformOptions {
                turn: ddi_engine::Turn::Mirror,
                ..Default::default()
            },
            show_deltas: true,
            ..Settings::default()
        };
        let model = OptionsModel::new(settings, world);
        options_texts(&model, &mut found);
        // Desktop's Plugins (`super::options_plugins`): every state of its
        // rows, its count at Basic and its Reset's question, and drawn.
        if platform == Platform::Desktop {
            plugins_walk(&env, &model, &mut found);
        }
        for r in [
            Reset::Settings,
            Reset::Songs,
            Reset::Everything,
            Reset::History,
            Reset::Advanced("Gameplay".into()),
            Reset::Advanced("Look".into()),
        ] {
            let (title, body, yes) = r.texts(&model);
            for t in [title, body, yes] {
                if in_code(&t) {
                    found.insert(line(&t));
                }
            }
        }
    }
    // The announcer studio's texts the walk of its page leaves folded.
    for t in studio_texts() {
        if in_code(&t) {
            found.insert(line(&t));
        }
        if joined(&t) {
            found.insert(format!("JOINED {}", line(&t)));
        }
    }
    found
}

/// Desktop's Plugins section in every state, through the model at both
/// levels and drawn at Advanced (its lead, its rows' notes).
fn plugins_walk(env: &Env, model: &OptionsModel, found: &mut BTreeSet<String>) {
    use super::options_plugins as p;
    let mut world = model.world.clone();
    world.sections = vec![p::section(&p::sample_view())];
    let model = OptionsModel::new(model.settings.clone(), world.clone());
    options_texts(&model, found);
    for t in model
        .data_at(Level::Advanced)
        .sections
        .iter()
        .map(|s| &s.lead)
        .filter(|l| !l.is_empty())
    {
        if in_code(t) || joined(t) {
            found.insert(line(t));
        }
    }
    let (title, body, yes) = Reset::Advanced(p::SECTION.into()).texts(&model);
    for t in [title, body, yes] {
        if in_code(&t) {
            found.insert(line(&t));
        }
    }
    for state in [p::PluginsView::default(), p::PluginsView {
        looking: true,
        ..p::PluginsView::default()
    }] {
        let mut world = world.clone();
        world.sections = vec![p::section(&state)];
        options_texts(&OptionsModel::new(model.settings.clone(), world), found);
    }
    // Drawn: the section's lead and rows on Options at Advanced.
    let settings = Settings {
        level: Level::Advanced,
        ..model.settings.clone()
    };
    let drawn = OptionsModel::new(settings, world);
    let mut h = Harness::new(DESIGN, [1280.0, 720.0], 1.0, TextMode::Own);
    h.push(super::options::OptionsScreen::new(env.clone(), drawn.data(), None).in_section());
    // Songs, where the plugins are a group (round ST1).
    for _ in 0..12 {
        if env.state.borrow().section == "Songs" {
            break;
        }
        h.key("Tab", "Tab");
    }
    h.run(0.3);
    assert_eq!(env.state.borrow().section, "Songs");
    for _ in 0..40 {
        h.key("ArrowDown", "ArrowDown");
        shown(&mut h, found);
    }
    // Drawn: each plugin's details dialog (its Copy pressed too).
    for plugin in p::sample_view().plugins {
        let mut h = Harness::new(DESIGN, [1280.0, 720.0], 1.0, TextMode::Own);
        h.push(p::dialog(env.clone(), plugin));
        shown(&mut h, found);
        h.tap(crate::PointerKind::Mouse, "Copy");
        h.answer_copy(true);
        shown(&mut h, found);
    }
}

/// Options' sections, rows, values, notes, headings and descriptions, and
/// the preview's line and layout.
fn options_texts(model: &OptionsModel, found: &mut BTreeSet<String>) {
    // At both levels (plan `ui-levels`): Basic's counts of what is
    // changed at Advanced, and Advanced's rows.
    for level in [Level::Basic, Level::Advanced] {
        options_texts_at(model, level, found);
    }
}

fn options_texts_at(model: &OptionsModel, level: Level, found: &mut BTreeSet<String>) {
    let data = model.data_at(level);
    let preview = data.preview_layout.iter();
    for o in data.sections.iter().flat_map(|s| &s.options).chain(preview) {
        for t in [&o.label, &o.note, &o.description]
            .into_iter()
            .chain(o.values())
            .chain(o.heading.as_ref())
        {
            if in_code(t) {
                found.insert(line(t));
            }
            if joined(t) {
                found.insert(format!("JOINED {}", line(t)));
            }
        }
    }
    for t in data
        .sections
        .iter()
        .map(|s| &s.name)
        .chain([&data.preview, &data.notice])
    {
        if in_code(t) {
            found.insert(line(t));
        }
        if joined(t) {
            found.insert(format!("JOINED {}", line(t)));
        }
    }
}

/// Options in every state the walk's plain one does not show: controllers
/// connected and saved, known devices, sharing, an announcer and pump
/// skins chosen, an import running, the notices; nothing written in code.
#[test]
fn every_options_row_is_a_message_or_data() {
    use crate::state::bind::Bound;
    use crate::state::settings::OffsetProfile;
    use ddi_engine::ConnectedPad;
    storage::install(Rc::new(MemoryStore::default()));
    assert!(ddi_l10n::set_language("qps-ploc"));
    let mut found = BTreeSet::new();
    for platform in [Platform::Web, Platform::Desktop] {
        for (pads_supported, importing) in [(true, false), (false, true)] {
            let world = World {
                platform,
                pads_supported,
                importing,
                importing_plays: importing,
                sample: Sample::Playing,
                plays: 1,
                imported: 2,
                shared: 1,
                folders: (platform == Platform::Desktop).then(Vec::new),
                noteskins: vec![
                    ("folder:x".into(), "X".into()),
                    ("pump/cmd".into(), "cmd".into()),
                ],
                default_lua_off: true,
                announcers: vec![("techno".into(), "Techno".into())],
                connected: vec![
                    ConnectedPad {
                        vendor_product: None,
                        id: "Pad (STANDARD GAMEPAD)".into(),
                        index: 0,
                        standard: true,
                    },
                    ConnectedPad {
                        vendor_product: Some([0x045e, 0x0b12]),
                        id: "Xbox".into(),
                        index: 1,
                        standard: true,
                    },
                ],
                share_url: "https://example.org/api".into(),
                ..World::default()
            };
            // Devices worded from their facts, from their ids, and one
            // only described.
            let profile = |id: &str, facts: Option<ddi_platform::DeviceFacts>| OffsetProfile {
                label: id.into(),
                id: id.into(),
                facts,
                offset: 0.01,
                calibrated: true,
                asked: None,
                last_seen: 0.0,
            };
            let audio = |name: Option<&str>, link| {
                Some(ddi_platform::DeviceFacts::Audio {
                    name: name.map(str::to_string),
                    rate: 44100,
                    latency_ms: 20,
                    link,
                })
            };
            let display = |name: Option<&str>, refresh_hz| {
                Some(ddi_platform::DeviceFacts::Display {
                    name: name.map(str::to_string),
                    width: 1280,
                    height: 720,
                    scale_percent: 150,
                    refresh_hz,
                })
            };
            use ddi_platform::AudioLink;
            let audio_profiles = vec![
                profile("48 kHz", None),
                profile("audio:48000:5:170", None),
                profile("audio:a", audio(None, Some(AudioLink::Wired))),
                profile("audio:b", audio(None, Some(AudioLink::Unknown))),
                profile("audio:c", audio(None, None)),
                profile("audio:d", audio(Some("Speakers"), None)),
            ];
            let display_profiles = vec![
                profile("display:1280x720@2", None),
                profile("display:a", display(None, Some(60))),
                profile("display:b", display(Some("Monitor"), None)),
            ];
            let settings = Settings {
                noteskin: Some("folder:x".into()),
                pump_noteskin: Some("pump/cmd".into()),
                announcer: Some("techno".into()),
                share_token: "token".into(),
                sharing: true,
                lane_cover: ddi_engine::LaneCover {
                    mode: ddi_engine::CoverMode::HiddenSudden,
                    ..Default::default()
                },
                audio_profiles,
                display_profiles,
                // The chat's rows show while it is on.
                twitch_chat: ddi_chat::Level::Messages,
                // The experimental settings' row, one of them changed.
                multiplayer_rules_first: true,
                ..Settings::default()
            };
            let mut model = OptionsModel::new(settings, world);
            for layout in ["dance-single", "dance-double"] {
                let at = model
                    .bind_layouts()
                    .iter()
                    .position(|l| l.id == layout)
                    .unwrap();
                model.change("bind_layout", at);
                model.bound(Bound::Pad {
                    id: "Xbox".into(),
                    table: vec![vec!["button:0".into()]; model.bind_layout.lane_count()],
                    start: Some("button:9".into()),
                    back: None,
                });
                // A generic pad's: faces by their places, a list of
                // controls, raw ones in words.
                model.bound(Bound::Pad {
                    id: "Pad (STANDARD GAMEPAD)".into(),
                    table: vec![
                        vec![
                            "button:0".into(),
                            "button:4".into(),
                            "button:20".into(),
                            "axis:1-".into()
                        ];
                        model.bind_layout.lane_count()
                    ],
                    start: Some("hat:0:up".into()),
                    back: Some("button:1".into()),
                });
                options_texts(&model, &mut found);
                model.add_pad_control("Pad (STANDARD GAMEPAD)", 0, "hat:1:left");
                options_texts(&model, &mut found);
            }
            model.add_key(0, "KeyQ");
            model.add_key(1, "KeyQ");
            options_texts(&model, &mut found);
            model.set_share_token("");
            options_texts(&model, &mut found);
            for r in [
                Reset::Songs,
                Reset::Everything,
                Reset::Noteskin("folder:x".into()),
                Reset::Noteskin("pump/cmd".into()),
                Reset::Announcer("techno".into()),
            ] {
                let (title, body, yes) = r.texts(&model);
                for t in [title, body, yes] {
                    if in_code(&t) {
                        found.insert(line(&t));
                    }
                }
            }
        }
    }
    ddi_l10n::set_language("en");
    assert!(found.is_empty(), "written in code: {found:#?}");
}

/// Every text of a page's `blocks`, as written (a page draws a Mono
/// block's lines each as data).
fn block_texts(blocks: &[Block], out: &mut Vec<String>) {
    for b in blocks {
        match b {
            Block::Heading(t)
            | Block::Subheading(t)
            | Block::Text(t)
            | Block::Muted(t)
            | Block::Note(t) => out.push(t.clone()),
            Block::Link { label, .. }
            | Block::Button { label, .. }
            | Block::Action { label, .. } => out.push(label.clone()),
            Block::Fold { label, body, .. } => {
                out.push(label.clone());
                block_texts(body, out);
            }
            Block::Zone { .. } | Block::Columns { .. } => {
                for inner in b.inner() {
                    block_texts(std::slice::from_ref(inner), out);
                }
            }
            Block::Field { label, hint, .. } => out.extend([label.clone(), hint.clone()]),
            Block::Actions(actions) => out.extend(actions.iter().map(|a| a.label.clone())),
            Block::Entry {
                text,
                detail,
                actions,
            } => {
                out.push(text.clone());
                out.extend(detail.clone());
                out.extend(actions.iter().map(|a| a.label.clone()));
            }
            Block::Code { copied, .. } => {
                out.push(super::code_plate::words(*copied).into());
            }
            Block::Mono(_) | Block::Gap => {}
        }
    }
}

/// Desktop's first-start offer of `count` song folders found.
fn folders_offer(env: &Env, count: usize) -> FoldersOfferDialog {
    let folders = (1..=count)
        .map(|i| format!("/Users/me/StepMania {i}/Songs"))
        .collect();
    FoldersOfferDialog::new(env.clone(), folders, Rc::new(|_, _| {}))
}

#[test]
fn every_text_shown_is_a_message_or_data() {
    storage::install(Rc::new(MemoryStore::default()));
    assert!(ddi_l10n::set_language("qps-ploc"));
    let found = walk();
    ddi_l10n::set_language("en");
    assert!(
        found.is_empty(),
        "shown as written in code, not through a message (add it to \
         locales/en/<area>.ftl and every other language; a JOINED line \
         is two messages put together in one run: make them one message \
         with variables; locales/README.md):\n  {}",
        found
            .iter()
            .map(|s| s.as_str())
            .collect::<Vec<_>>()
            .join("\n  ")
    );
}

/// The same walk with each message in its plain wording (the Basic
/// level, Show advanced options Off; plan `ui-levels`, stage
/// 2): song select's radar, the results, calibration's page and the rest
/// shown as a new player sees them.
#[test]
fn every_text_shown_at_basic_is_a_message_or_data() {
    storage::install(Rc::new(MemoryStore::default()));
    assert!(ddi_l10n::set_language("qps-ploc"));
    ddi_l10n::set_advanced(false);
    let found = walk();
    ddi_l10n::set_language("en");
    ddi_l10n::set_advanced(true);
    assert!(
        found.is_empty(),
        "shown at Basic as written in code, not through a message:\n  {}",
        found
            .iter()
            .map(|s| s.as_str())
            .collect::<Vec<_>>()
            .join("\n  ")
    );
}

#[test]
fn moved_screens_show_no_text_written_in_code() {
    storage::install(Rc::new(MemoryStore::default()));
    assert!(ddi_l10n::set_language("qps-ploc"));
    let env = env();
    for desktop in [false, true] {
        let mut h = harness();
        h.push(sample::start_screen(&env, desktop));
        h.run(0.5);
        let texts = h.texts();
        assert!(
            texts.iter().any(|t| t.starts_with("«Fŕéépļáý")),
            "{texts:?}"
        );
        let left: Vec<&String> = texts.iter().filter(|t| in_code(t)).collect();
        assert!(left.is_empty(), "the start menu: {left:?}");
    }
    // The pages and the folders offer, wide and on a phone, on both
    // shells' wording.
    for (design, size) in [(DESIGN, [1280.0, 720.0]), (COMPACT, [390.0, 844.0])] {
        let check = |what: &str, push: &dyn Fn(&mut Harness)| {
            let mut h = Harness::new(design, size, 1.0, TextMode::Own);
            push(&mut h);
            h.run(0.5);
            let texts = h.texts();
            let left: Vec<&String> = texts.iter().filter(|t| in_code(t) || joined(t)).collect();
            assert!(left.is_empty(), "{what}: {left:?}");
        };
        check("calibration", &|h| h.push(sample::calibration_screen(&env)));
        for count in [1, 7] {
            check("the folders offer", &|h| h.push(folders_offer(&env, count)));
        }
        for platform in [Platform::Web, Platform::Desktop] {
            let mut env = env.clone();
            env.platform = platform;
            let c = credits::sample();
            check("the credits", &|h| h.push(sample::credits_screen(&env, &c)));
            // Its end: Special thanks, the closing entries and the
            // thank-you line (round CR1d).
            check("the credits' end", &|h| {
                h.push(sample::credits_screen(&env, &c));
                h.run(0.05);
                h.key("ArrowDown", "ArrowDown");
                h.key("End", "End");
                h.run(0.5);
                // A page up: Special thanks over the closing entries.
                h.key("PageUp", "PageUp");
                h.run(0.5);
                let texts = h.texts();
                assert!(
                    texts.iter().any(|t| t.contains("Špéçíáļ")),
                    "{texts:?}"
                );
            });
        }
    }
    // Every block of the pages, not only what shows at once: the credits
    // on each shell, calibration's menu with devices and the last runs'
    // lines, the credits waiting.
    let mut settings = Settings::default();
    for (list, kind) in [
        (&mut settings.audio_profiles, "audio"),
        (&mut settings.display_profiles, "display"),
    ] {
        Settings::set_profile_offset(
            list,
            &ddi_platform::DeviceFingerprint::new(format!("{kind}:1"), "Device"),
            0.02,
        );
    }
    settings.display_profiles[0].calibrated = false;
    let runs: Vec<String> = [
        RunEnd::DeviceChanged,
        RunEnd::Unreliable {
            out_of_range: false,
        },
        RunEnd::Unreliable { out_of_range: true },
        RunEnd::Right,
        RunEnd::Set { seconds: -0.012 },
    ]
    .into_iter()
    .flat_map(|end| super::calibration::MODES.map(|m| run_line(m, end)))
    .collect();
    let mut docs = vec![
        (
            "calibration",
            super::calibration::doc(&settings, 250.0, &runs, &Default::default()),
        ),
        ("the credits", credits::waiting(None)),
        ("the credits", credits::waiting(Some("No such file"))),
    ];
    for platform in [Platform::Web, Platform::Desktop] {
        docs.push(("the credits", credits::doc(&credits::sample(), platform)));
        // Every level of the roll's pop-ups, at both levels of words.
        for advanced in [false, true] {
            ddi_l10n::at_level(advanced, || {
                let c = credits::sample();
                for key in super::credits_detail::every_key(&c, platform) {
                    let n = super::credits_detail::level(&c, &key, platform).expect("a level");
                    docs.push((
                        "the credits' pop-up",
                        super::page::PageDoc {
                            title: super::page::PageTitle::new(
                                ddi_l10n::UiText::data(&n.title),
                                ddi_l10n::UiText::data(&n.title),
                            ),
                            blocks: n.blocks,
                        },
                    ));
                }
            });
        }
    }
    // The experimental settings in each state a switch shows: at its
    // default, changed, given by the page's address both ways, after
    // Forget this screen.
    {
        use super::experimental::{Notice, Press, confirm_texts, doc};
        let changed = Settings {
            multiplayer_watch_link: true,
            ..Settings::default()
        };
        let changed = Settings {
            cache_cap_gb: 16,
            ..changed
        };
        for platform in [Platform::Web, Platform::Desktop] {
            docs.push(("experimental", doc(&Settings::default(), platform, None, None)));
            docs.push(("experimental", doc(&changed, platform, None, None)));
        }
        // Desktop's cache size in each state its line shows.
        for view in [
            super::experimental::CacheView::default(),
            super::experimental::CacheView {
                measured: Some((1_200_000_000, 230_000_000)),
                clearing: true,
                cleared: None,
            },
            super::experimental::CacheView {
                measured: Some((300_000_000, 0)),
                clearing: false,
                cleared: Some(900_000_000),
            },
        ] {
            docs.push(("experimental", doc(&changed, Platform::Desktop, None, Some(&view))));
        }
        let copy = crate::state::experimental::action("log.copy").unwrap();
        for notice in [Notice::Forgotten, Notice::CopyRefused(copy)] {
            docs.push(("experimental", doc(&changed, Platform::Web, Some(notice), None)));
        }
        crate::state::settings::give_hidden(Some(true), Some(false));
        docs.push(("experimental", doc(&changed, Platform::Web, None, None)));
        crate::state::settings::forget_all_given();
        for p in [Press::ResetAll, Press::Forget] {
            let (title, body, yes) = confirm_texts(&p);
            for t in [title, body, yes] {
                assert!(!in_code(&t), "{t}");
            }
        }
    }
    for (what, doc) in docs {
        let mut texts = vec![doc.title.text.clone(), doc.title.heading.clone()];
        block_texts(&doc.blocks, &mut texts);
        let left: Vec<&String> = texts.iter().filter(|t| in_code(t) || joined(t)).collect();
        assert!(left.is_empty(), "{what}: {left:?}");
    }
    let (title, body, yes) = super::calibration::reset_texts();
    for t in [title, body, yes] {
        assert!(!in_code(&t), "{t}");
    }
    // The results, wide and on a phone, as a play's and a replay's.
    for (design, size) in [(DESIGN, [1280.0, 720.0]), (COMPACT, [390.0, 844.0])] {
        for (replay, ddi) in [(false, false), (true, false), (true, true)] {
            let mut data = sample::results();
            if ddi {
                // DDI's: a grade of two words, both words of a tier with
                // its early and late counts, its own stats and note.
                use ddi_engine::rules::ddi;
                let rules = ddi::ruleset(&ddi::DdiOptions {
                    boos: true,
                    practice: true,
                    ..Default::default()
                });
                let (early, late) = rules.names.sides(ddi_engine::Judgement::W2);
                data.grade = ddi::ABSOLUTE_DITO.into();
                data.judgements[1].name =
                    ddi_l10n::UiText::data(format!("{early} / {late}")).into();
                data.judgements[1].sides = Some([3, 4]);
                data.lamp = Some(ddi_l10n::UiText::data("GLORIOUS FLAG").into());
                data.stats = vec![
                    (ddi_l10n::msg::results::early_late().into(), "3 / 4".into()),
                    (
                        ddi_l10n::msg::results::ddi_percent().into(),
                        "99.50%".into(),
                    ),
                    (ddi_l10n::msg::results::ddi_score().into(), "1185020".into()),
                    (ddi_l10n::msg::results::ddi_accuracy().into(), "96.60%".into()),
                    (ddi_l10n::msg::results::ddi_combo().into(), "200672".into()),
                ];
                // The longest of the next letter's lines.
                data.next_grade = Some(
                    ddi_l10n::msg::results::ddi_next_absolute_all(
                        ddi_l10n::UiText::data("AD"),
                        ddi_l10n::UiText::data(ddi::W0_WORD),
                        14,
                    )
                    .into(),
                );
                data.mods = super::play::ddi_summary(&rules.ddi.unwrap()).join(" · ");
                data.notes = vec![
                    ddi_l10n::msg::results::note_practice("1:35").into(),
                    ddi_l10n::msg::results::note_rejudged("ITG", "DDI").into(),
                    ddi_l10n::msg::results::note_presses_corrected("keyboard", "+9.0").into(),
                ];
            }
            if replay {
                super::play::mark_replay(
                    &mut data,
                    super::data::ResultsKind::Replay,
                    &ddi_l10n::msg::results::played_at("2026-10-16 14:03"),
                );
            }
            let mut h = Harness::new(design, size, 1.0, TextMode::Own);
            h.push(super::results::ResultsScreen::new(
                env.clone(),
                data,
                super::results::ResultsActions::default(),
            ));
            h.run(0.5);
            let texts = h.texts();
            let left: Vec<&String> = texts.iter().filter(|t| in_code(t) || joined(t)).collect();
            assert!(left.is_empty(), "the results: {left:?}");
        }
    }
    // The announcer studio: its page's texts (the page's own chrome is
    // the pages'), and the frame of its scenes, wide and on a phone.
    let texts = studio_texts();
    assert!(texts.iter().any(|t| t.starts_with("«Ďŕóp")), "{texts:?}");
    let left: Vec<&String> = texts.iter().filter(|t| in_code(t) || joined(t)).collect();
    assert!(left.is_empty(), "the announcer studio: {left:?}");
    for (design, size) in [(DESIGN, [1280.0, 720.0]), (COMPACT, [844.0, 390.0])] {
        let mut h = Harness::new(design, size, 1.0, TextMode::Own);
        stage_frame(&mut h, &env, ddi_l10n::UiText::data("One hundred combo!"));
        h.run(0.1);
        let texts = h.texts();
        assert!(
            texts.iter().any(|t| t == "‹One hundred combo!›"),
            "{texts:?}"
        );
        let left: Vec<&String> = texts.iter().filter(|t| in_code(t) || joined(t)).collect();
        assert!(left.is_empty(), "the studio's scene frame: {left:?}");
    }
    // The chart editor and everything it opens, wide and on a phone, on
    // both shells' wording.
    for (design, size) in [(DESIGN, [1280.0, 720.0]), (COMPACT, [844.0, 390.0])] {
        let mut found = BTreeSet::new();
        let harness = || Harness::new(design, size, 1.0, TextMode::Own);
        for platform in [Platform::Web, Platform::Desktop] {
            let mut env = env.clone();
            env.platform = platform;
            editor_walk(&env, &harness, true, &mut found);
        }
        assert!(found.is_empty(), "the editor at {size:?}: {found:?}");
    }
    ddi_l10n::set_language("en");
}

#[test]
fn the_editor_speaks_japanese() {
    storage::install(Rc::new(MemoryStore::default()));
    ddi_l10n::set_language("ja");
    let mut env = env();
    env.platform = Platform::Desktop;
    let mut h = harness();
    h.push(sample::editor_screen(&env, false));
    h.run(0.5);
    let texts = h.texts();
    for t in [
        "編集 · Some Things Must",
        "スナップ 16分 · タップ / ホールド",
        "停止 0.5秒",
        "現在位置：",
        "選択した拍：2–4",
    ] {
        assert!(texts.iter().any(|s| s == t), "{t}: {texts:?}");
    }
    h.ui.broadcast(
        Message::new(super::editor::TIMING).with("Action", Param::Str("seg:speed".into())),
    );
    h.run(0.5);
    let texts = h.texts();
    assert!(texts.iter().any(|s| s == "4拍目のスピード"), "{texts:?}");
    assert!(texts.iter().any(|s| s == "‹  倍率：1.5  ›"), "{texts:?}");
    ddi_l10n::set_language("en");
}

#[test]
fn a_new_language_rebuilds_the_screens_in_place() {
    storage::install(Rc::new(MemoryStore::default()));
    ddi_l10n::set_language("en");
    let env = env();
    let mut h = harness();
    h.push(sample::start_screen(&env, true));
    h.run(0.5);
    assert!(h.texts().iter().any(|t| t == "Freeplay"));
    ddi_l10n::set_language("ja");
    h.ui.rebuild_all();
    h.run(0.1);
    let texts = h.texts();
    assert!(texts.iter().any(|t| t == "フリープレイ"), "{texts:?}");
    assert!(!texts.iter().any(|t| t == "Freeplay"), "{texts:?}");
    ddi_l10n::set_language("en");
}

#[test]
fn the_language_row_offers_pseudo_languages_with_the_debug_overlay() {
    storage::install(Rc::new(MemoryStore::default()));
    ddi_l10n::set_language("en");
    let find = |model: &OptionsModel| {
        model
            .data()
            .sections
            .into_iter()
            .flat_map(|s| s.options)
            .find(|o| o.id == "language")
            .expect("the Language row")
    };
    let mut model = OptionsModel::new(Settings::default(), World::default());
    let row = find(&model);
    let values: Vec<String> = row.values().to_vec();
    // A preview is offered to everyone.
    assert_eq!(values, ["As the system (English)", "English", "日本語"]);
    assert_eq!(row.index, 0);
    model.settings.debug = true;
    let values: Vec<String> = find(&model).values().to_vec();
    assert_eq!(
        values,
        [
            "As the system (English)",
            "English",
            "日本語",
            "Ƥšéúðó-áççéñţš",
            "Ｐｓｅｕｄｏ－ｗｉｄｅ"
        ]
    );
    model.change("language", 3);
    assert_eq!(model.settings.language.as_deref(), Some("qps-ploc"));
    // Chosen, it stays offered with the overlay off.
    model.settings.debug = false;
    let row = find(&model);
    assert_eq!(
        row.values().last().map(String::as_str),
        Some("Ƥšéúðó-áççéñţš")
    );
    assert_eq!(row.index, 3);
    model.change("language", 2);
    assert_eq!(model.settings.language.as_deref(), Some("ja"));
    model.change("language", 0);
    assert_eq!(model.settings.language, None);
}

/// Round PX-L: under each language's own name, quieter, its name in the
/// UI's language where they differ: "Japanese" under 日本語 in English,
/// 英語 under English in Japanese; none under the UI's own language, the
/// system's choice (its own sentence) or a pseudo-language. The card says
/// it of the language chosen (its note).
#[test]
fn each_language_is_named_in_the_ui_language_under_its_own() {
    use super::options_choosers::Make;
    storage::install(Rc::new(MemoryStore::default()));
    let rows = |model: &OptionsModel| -> Vec<super::data::OptionDef> {
        model.data().sections.into_iter().flat_map(|s| s.options).collect()
    };
    let tiles = |model: &OptionsModel| -> Vec<(String, String)> {
        let spec = super::options_explained::spec(model, "language", &rows(model), Make::All).expect("Explained");
        spec.tiles.into_iter().map(|t| (t.label, t.note)).collect()
    };
    let note = |model: &OptionsModel| rows(model).into_iter().find(|o| o.id == "language").unwrap().note;
    for tag in ["en", "ja"] {
        ddi_l10n::set_language(tag);
        let settings = Settings {
            debug: true,
            ..Settings::default()
        };
        let mut model = OptionsModel::new(settings, World::default());
        let system = String::from(ddi_l10n::msg::options::explain_language_system());
        let (english, japanese) = if tag == "en" { ("", "Japanese") } else { ("英語", "") };
        let got = tiles(&model);
        assert_eq!(got[0].1, system, "{tag}");
        assert_eq!(got[1], ("English".to_string(), english.to_string()), "{tag}");
        assert_eq!(got[2], ("日本語".to_string(), japanese.to_string()), "{tag}");
        // The pseudo-languages (offered with the debug overlay) need none.
        assert_eq!(got.len(), 5, "{tag}: {got:?}");
        assert!(got[3..].iter().all(|(_, n)| n.is_empty()), "{tag}: {got:?}");
        // The card: the system's choice says nothing more; a language
        // other than the UI's is named under it.
        assert_eq!(note(&model), "", "{tag}");
        let other = if tag == "en" { "ja" } else { "en" };
        model.settings.language = Some(other.into());
        let named = if tag == "en" { "Japanese" } else { "英語" };
        assert_eq!(note(&model), named, "{tag}");
        model.settings.language = Some(tag.into());
        assert_eq!(note(&model), "", "{tag}");
    }
    ddi_l10n::set_language("en");
}

#[test]
fn styles_and_lanes_are_named_by_their_messages() {
    use super::data::{lane_name, style_name};
    ddi_l10n::set_language("en");
    assert_eq!(&*style_name("dance-single", "Single"), "Single");
    assert_eq!(&*style_name("danoni-9A", "9A keys"), "9A keys");
    assert_eq!(&*style_name("generic-3", "3 lanes"), "3 lanes");
    assert_eq!(&*style_name("kb7-single", "kb7"), "kb7");
    let single = ddi_chart::Layout::builtin("dance-single").unwrap();
    let names: Vec<String> = (0..4).map(|i| lane_name(&single, i).to_string()).collect();
    assert_eq!(names, ["Left", "Down", "Up", "Right"]);
    // The pads of a two-pad style, as the chart crate labels them.
    for id in ["dance-double", "pump-halfdouble", "pump-double"] {
        let layout = ddi_chart::Layout::builtin(id).unwrap();
        for (i, lane) in layout.lanes.iter().enumerate() {
            assert_eq!(&*lane_name(&layout, i), lane.label(), "{id}");
        }
    }
    let pump = ddi_chart::Layout::builtin("pump-single").unwrap();
    let names: Vec<String> = (0..5).map(|i| lane_name(&pump, i).to_string()).collect();
    assert_eq!(
        names,
        ["Down-left", "Up-left", "Center", "Up-right", "Down-right"]
    );
    // Dancing☆Onigiri's lanes as the chart crate labels them in English.
    for mode in ["5", "7", "9A", "9B"] {
        let layout = ddi_chart::Layout::builtin(&format!("danoni-{mode}")).unwrap();
        for (i, lane) in layout.lanes.iter().enumerate() {
            assert_eq!(&*lane_name(&layout, i), lane.label());
        }
    }
    ddi_l10n::set_language("ja");
    assert_eq!(&*style_name("dance-double", "Double"), "ダブル");
    assert_eq!(&*lane_name(&single, 0), "左");
    let five = ddi_chart::Layout::builtin("danoni-5").unwrap();
    assert_eq!(&*lane_name(&five, 4), "5 · おにぎり");
    ddi_l10n::set_language("en");
}

#[test]
fn chart_versions_are_named_by_their_messages() {
    use ddi_chart::simplify::Derivation;
    let versions = [
        Derivation::WithoutOnigiri { source: 0 },
        Derivation::WithoutCenter { source: 0 },
        Derivation::FromPumpSingle { source: 0 },
        Derivation::FromFiveKeys { source: 0 },
    ];
    ddi_l10n::set_language("en");
    for d in &versions {
        assert!(!super::select::version_name(d.kind()).is_empty());
    }
    assert!(ddi_l10n::set_language("qps-ploc"));
    for d in &versions {
        let name = super::select::version_name(d.kind());
        assert!(name.starts_with('«'), "{name}");
    }
    ddi_l10n::set_language("en");
}
