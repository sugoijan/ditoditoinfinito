use std::rc::Rc;

use ddi_actor::{Actor, Kind};
use ddi_ui::look::{self, Look, Spec};
use ddi_ui::screens::{self, COMPACT, DESIGN, Env, sample};
use ddi_ui::testing::Harness;
use ddi_ui::{PointerKind, TextMode};

use super::tunables::{parse, parse_color};
use super::*;

fn names(a: &Actor, out: &mut Vec<String>) {
    if !a.name.is_empty() {
        out.push(a.name.clone());
    }
    for c in a.children() {
        names(c, out);
    }
}

fn has_parts(a: &Actor, parts: &[&str]) {
    let mut n = Vec::new();
    names(a, &mut n);
    for p in parts {
        assert!(n.iter().any(|x| x == p), "no {p} in {n:?}");
    }
}

fn env(theme: &Rc<Infinito>) -> Env {
    let fold: ddi_ui::dev_widgets::FoldFn =
        Rc::new(|s: &str| ddi_library::search::Fold::nfkd(&ddi_library::search::Nfkd, s));
    Env::new(theme.clone(), fold)
}

fn harness(size: [f32; 2], design: [f32; 2]) -> Harness {
    let mut h = Harness::new(DESIGN, size, 1.0, TextMode::Mirror);
    h.ui.set_design(design);
    h
}

#[test]
fn the_shipped_tunables_parse() {
    let t = Infinito::new();
    assert_eq!(t.color("Accent"), parse_color("#ff6ea0"));
    assert_eq!(t.metric("Design.Width"), Some(1280.0));
    assert_eq!(t.metric("Numbers.Weight"), Some(800.0));
    assert_eq!(
        &*t.font_for("Numbers").unwrap(),
        "Iosevka Custom, Iosevka Term, monospace"
    );
    assert!(t.font().unwrap().starts_with("Iosevka Term"));
    // The display face (the credits' closing line, round CR1d): Dosis
    // first, the language's faces after it, so Japanese draws in its own
    // bold face at the same size.
    assert_eq!(
        &*t.font_for("Display").unwrap(),
        "Dosis, Iosevka Term, system-ui, sans-serif"
    );
    let ja = ddi_l10n::find("ja").unwrap();
    let stack = ddi_l10n::in_language(ja, || t.font_for("Display").unwrap());
    assert!(
        stack.starts_with("Dosis, Noto Sans CJK JP,"),
        "{stack}"
    );
    assert_eq!(
        parse_color("#0a090db8"),
        Some([10.0 / 255.0, 9.0 / 255.0, 13.0 / 255.0, 184.0 / 255.0])
    );
    assert_eq!(parse_color("#12345"), None);
    // Unknown keys and sections are refused.
    assert!(parse(TUNABLES).is_ok());
    assert!(parse(&format!("{TUNABLES}\n[extra]\na = 1\n")).is_err());
    assert!(parse(&TUNABLES.replace("numbers_weight", "weight")).is_err());
    assert!(parse(&TUNABLES.replace("\"#ff6ea0\"", "\"pink\"")).is_err());
    // The tables are the file's.
    let t2 = parse(TUNABLES).unwrap();
    // (DDI's tier colors come from the engine's table, not the file.)
    assert_eq!(
        t2.colors.len() + crate::judgment_colors().count(),
        t.keys().iter().filter(|k| k.starts_with("color:")).count()
    );
}

#[test]
fn the_plain_looks_components_are_restyled_with_their_parts() {
    let t = Infinito::new();
    let s = |w, h, text: &str| Spec::new([w, h], text);
    for (name, spec, parts) in [
        ("Button", s(120.0, 44.0, "Go"), &["Plate", "Label"][..]),
        (
            "Toggle",
            s(400.0, 42.0, "Reverse"),
            &["Plate", "Label", "Box", "Mark"],
        ),
        (
            "List.Row",
            s(400.0, 46.0, ""),
            &["Plate", "Banner", "Title", "Subtitle"],
        ),
        ("List.Header", s(400.0, 30.0, ""), &["Plate", "Title"]),
        ("List.Bar", s(4.0, 400.0, ""), &["Track", "Thumb"]),
        ("TextField", s(560.0, 42.0, "Search"), &["Box", "Hint"]),
        (
            "Popup.Item",
            s(560.0, 36.0, "Sweeteners"),
            &["Plate", "Text", "Note"],
        ),
        (
            "Panel",
            s(384.0, 230.0, "Timing"),
            &["Plate", "Title", "Note"],
        ),
        (
            "SongList.Row",
            s(596.0, 64.0, ""),
            &[
                "Plate", "Banner", "Title", "Subtitle", "Right", "Chosen", "Level", "Grade",
                "Flag", "New", "NewLabel", "NoCharts",
            ],
        ),
        (
            "SongList.Header",
            s(596.0, 64.0, ""),
            &["Plate", "Chevron", "Cover", "Title", "Count"],
        ),
        (
            "StyleTab",
            s(0.0, 32.0, "Single").with_items(["5"]),
            &["Plate", "Label", "Count", "Extent"],
        ),
        (
            "ChartLadder.Empty",
            s(560.0, 150.0, "No"),
            &["Title", "Hint"],
        ),
        (
            "ChartButton",
            s(56.0, 44.0, "13"),
            &["Plate", "Meter", "Assist"],
        ),
        (
            "KeyHint",
            s(0.0, 22.0, "Song").with_items(["↑", "↓"]),
            &["Label", "Extent", "Key0", "Key1"],
        ),
        ("Pill", s(60.0, 26.0, "×2.5"), &["Plate", "Label", "Extent"]),
        ("Link", s(60.0, 32.0, "Options"), &["Label", "Extent"]),
        (
            "Screen.Header",
            s(1280.0, 64.0, "SELECT MUSIC").with_items(["Dito"]),
            &["Plate", "Back", "Wordmark", "Title"],
        ),
        ("Screen.Footer", s(1280.0, 40.0, ""), &["Plate"]),
        (
            "Results.Judgement",
            s(400.0, 28.0, "Great"),
            &["Name", "Bar", "Count"],
        ),
        (
            "Results.Score",
            s(400.0, 70.0, ""),
            &["Grade", "Score", "Ex"],
        ),
        (
            "Options.Section",
            s(208.0, 44.0, "Rules"),
            &["Plate", "Title", "Mark"],
        ),
        ("Options.Tile", s(296.0, 180.0, ""), &["Plate", "Edge"]),
        ("Options.Row", s(600.0, 42.0, "Speed"), &["Plate", "Label"]),
        (
            "Options.Description",
            s(976.0, 60.0, ""),
            &["Title", "Note"],
        ),
        (
            "Options.Preview",
            s(344.0, 500.0, "Dito"),
            &["Plate", "Title"],
        ),
        ("PlayButton", s(300.0, 48.0, "PLAY"), &["Plate", "Label"]),
        ("IconButton", s(44.0, 44.0, "‹"), &["Plate", "Label"]),
        ("Volume", s(40.0, 40.0, ""), &["Plate", "Icon"]),
        ("Page.Icon", s(32.0, 32.0, ""), &["Plate", "Icon"]),
        (
            "Volume.Popup",
            s(40.0, 176.0, ""),
            &["Plate", "Track", "Fill", "Knob", "Value"],
        ),
        (
            "Search.Clear",
            s(28.0, 28.0, ""),
            &["Plate", "Bar0", "Bar1"],
        ),
        ("StyleButton", s(300.0, 36.0, "Single"), &["Plate", "Label"]),
    ] {
        let a = t
            .component(name, &spec)
            .unwrap_or_else(|| panic!("no {name}"));
        has_parts(&a, parts);
    }
}

#[test]
fn the_toggle_is_an_empty_box_while_off() {
    let t = Infinito::new();
    let mut a = look::component(&t, "Toggle", &Spec::new([400.0, 42.0], "Reverse"));
    let bx = ddi_ui::widgets::part(&mut a, "Box").unwrap();
    // An outline, nothing filling it.
    let Kind::Sprite(s) = &bx.kind else { panic!() };
    assert_eq!(s.shape.outline, 2.0);
    let mark = ddi_ui::widgets::part(&mut a, "Mark").unwrap();
    ddi_ui::widgets::play(mark, "Off");
    mark.finish_tweening();
    assert_eq!(mark.current().diffuse[0][3], 0.0);
    // The plain look's too.
    let mut p = look::component(&look::Plain, "Toggle", &Spec::new([400.0, 42.0], "Reverse"));
    assert_eq!(
        ddi_ui::widgets::part(&mut p, "Box")
            .unwrap()
            .children()
            .len(),
        4
    );
}

/// A toggle's label has the room up to its box, and no more.
#[test]
fn a_toggles_label_ends_before_its_box() {
    let t = Infinito::new();
    for w in [400.0, 712.0] {
        let mut a = look::component(&t, "Toggle", &Spec::new([w, 34.0], "Reverse"));
        let label = ddi_ui::widgets::part(&mut a, "Label").unwrap();
        let Kind::Text(text) = &label.kind else {
            panic!()
        };
        let end = label.current().pos[0] + text.max_width;
        let bx = ddi_ui::widgets::part(&mut a, "Box").unwrap();
        // The box is placed by its left.
        assert_eq!(bx.current().pos[0] - end, 12.0, "{w}");
    }
}

#[test]
fn a_chart_button_marks_a_generated_version_with_a_dot() {
    let t = Infinito::new();
    let mut b = look::component(&t, "ChartButton", &Spec::new([56.0, 44.0], "13"));
    let shown = |b: &mut Actor, command: &str| {
        ddi_ui::widgets::play(b, command);
        b.finish_tweening();
        ddi_ui::widgets::part(b, "Assist")
            .unwrap()
            .current()
            .diffuse[0][3]
    };
    assert_eq!(shown(&mut b, "Hard"), 0.0);
    assert_eq!(shown(&mut b, "Assisted"), 1.0);
    assert_eq!(shown(&mut b, "Original"), 0.0);
    assert_eq!(shown(&mut b, "Converted"), 1.0);
}

#[test]
fn the_wheel_makes_room_for_the_selected_row() {
    let t = Infinito::new();
    let w = |d| t.wheel("Wheel", d).unwrap();
    // The selected row (76) centered on the line; neighbours 6 from it.
    assert_eq!(w(0.0).y, -10.0);
    assert_eq!(w(1.0).y, 16.0);
    assert_eq!(w(-1.0).y, -10.0);
    assert_eq!(w(2.0).x, 20.0);
    assert!((w(3.0).alpha - 0.67).abs() < 1e-5);
    assert_eq!(w(10.0).alpha, 0.3);
    // Continuous through a glide.
    let mut last = w(-2.0).y;
    for i in -200..=200 {
        let y = w(i as f32 / 100.0).y;
        assert!(y >= last && y - last < 0.5, "{y} after {last}");
        last = y;
    }
}

/// Runs every screen with the theme: what the shipped file holds is
/// what is read, and everything read is in it.
#[test]
fn every_tunable_is_used_and_every_one_asked_for_is_there() {
    let theme = Rc::new(Infinito::new());
    let env = env(&theme);
    let state = env.state.clone();
    let _ = screens::design_for(&*theme, [844.0, 390.0]);
    let mut title = harness([1280.0, 720.0], DESIGN);
    title.push(sample::start_screen(&env, true));
    title.run(0.3);
    // The credits' roll, rolling (its band, speed, ease and idle time).
    let mut roll = harness([1280.0, 720.0], DESIGN);
    roll.push(sample::credits_screen(&env, &screens::credits::sample()));
    roll.run(4.0);
    assert_eq!(state.borrow().credits.as_ref().unwrap().state, "rolling");
    // The mouse moved (how far counts) and an entry's mark (round CR1b).
    roll.hover([200.0, 200.0]);
    roll.hover([400.0, 400.0]);
    roll.key("ArrowDown", "ArrowDown");
    roll.run(0.1);
    // Song select, then results (both panel sets), then options.
    let mut h = harness([1280.0, 720.0], DESIGN);
    h.push(sample::select_screen(&env, None));
    h.run(0.5);
    // A greyed song, a header, the search's popup.
    for _ in 0..3 {
        h.key("Tab", "Tab");
    }
    h.key("ArrowUp", "ArrowUp");
    h.run(0.3);
    assert!(state.borrow().greyed);
    for _ in 0..4 {
        h.key("ArrowUp", "ArrowUp");
        h.run(0.3);
    }
    h.run(0.3);
    assert!(state.borrow().header.is_some());
    h.key("Slash", "/");
    h.sync("Swe", [3, 3], None);
    h.run(0.3);
    assert!(state.borrow().popup);
    for _ in 0..3 {
        if h.ui.text_field().is_some() {
            h.key("Escape", "Escape");
        }
    }
    h.tap(PointerKind::Mouse, "ClearSearch");
    h.run(0.3);
    assert_eq!(state.borrow().search, "");
    // The next lit style (Sweeteners has no pump charts), then play.
    h.key("Tab", "Tab");
    h.run(0.3);
    assert!(!state.borrow().greyed);
    h.key("Enter", "Enter");
    h.run(0.5);
    assert_eq!(state.borrow().screen, "results");
    // Every panel set (the last has the lanes), once keys are taken.
    h.run(ddi_ui::screens::results::SETTLE);
    for _ in 0..2 {
        h.key("ArrowRight", "ArrowRight");
        h.run(0.2);
    }
    h.key("Escape", "Escape");
    h.run(0.5);
    h.tap(PointerKind::Mouse, "Link.Options");
    h.run(0.5);
    assert_eq!(state.borrow().screen, "options");
    // The start prompt.
    let mut p = harness([1280.0, 720.0], DESIGN);
    p.push(sample::prompt_screen(
        &env,
        screens::prompt::PromptStep::Ready,
    ));
    p.run(0.3);
    assert_eq!(state.borrow().screen, "prompt");
    // Its loading screen.
    let mut p = harness([1280.0, 720.0], DESIGN);
    p.push(sample::prompt_screen(
        &env,
        screens::prompt::PromptStep::Loading,
    ));
    p.run(0.6);
    // The compact layout.
    let mut c = harness([844.0, 390.0], COMPACT);
    c.push(sample::select_screen(&env, None));
    c.run(0.5);
    assert!(state.borrow().compact);
    let mut c = harness([390.0, 844.0], COMPACT);
    c.push(sample::select_screen(&env, None));
    c.run(0.5);
    assert!(state.borrow().compact);
    // Settings on a phone, sideways and upright: its home and a section.
    for size in [[844.0, 390.0], [390.0, 844.0]] {
        let mut o = harness(size, COMPACT);
        o.push(sample::options_screen(&env, None));
        o.run(0.3);
        assert!(state.borrow().compact);
        let mut o = harness(size, COMPACT);
        o.push(sample::options_section_screen(&env, None));
        o.run(0.3);
        assert!(state.borrow().compact);
    }
    // And wide, a section's preview and description.
    let mut o = harness([1280.0, 720.0], DESIGN);
    o.push(sample::options_section_screen(&env, None));
    o.run(0.3);
    // The plain components the screens do not use.
    for material in [
        KeycapMaterial::Satin,
        KeycapMaterial::LightSatin,
        KeycapMaterial::GraySatin,
    ] {
        theme.set_keycap_material(material);
        theme.component(
            "KeyHint",
            &Spec::new([0.0, 26.0], "Play").with_items(["enter"]),
        );
    }
    theme.set_keycap_material(KeycapMaterial::DeepGraySatin);
    for name in [
        "Toggle",
        "OptionRow.Cursor",
        "List.Row",
        "List.Header",
        "List.Bar",
        // The ring `Ui::mark` draws (the announcer studio's scenes).
        "Mark",
        // A room's stage's Ready card and the audience's page (the
        // walk's prompt is a solo play's).
        "Dialog.Glass",
    ] {
        theme.component(name, &Spec::new([400.0, 42.0], "x"));
    }
    let _ = theme.color("Background");
    // An ITG FA+ play's white Fantastics (the sample plays ITG).
    let _ = theme.color("Judgement.W1White");
    // DDI's Boo, whose word a play shows (the sample's results count
    // none), and DDI's tiers (the sample plays ITG): the engine's table
    // (`ddi_engine::rules::colors::DDI`), as the play draws them.
    let _ = theme.color("Judgement.Boo");
    for (name, c) in crate::judgment_colors() {
        assert_eq!(theme.color(&name), Some(c), "{name}");
    }
    // The results' timing histogram, in a panel set the results do not
    // show until the sets' picker comes (`Settings::results_panels`).
    let _ = theme.color("Graph.Bar");
    // The chart editor's audio view (the editor is not run here).
    for i in 1..=5 {
        let _ = theme.color(&format!("Editor.Audio.Ramp{i}"));
    }
    let _ = theme.color("Editor.Audio.Wave");
    // The note choosers' Outline (Options' choosers are not opened here).
    let _ = theme.color("Chooser.Kept");
    let _ = theme.color("Chooser.Simplified");
    // The ground under a still (Settings' cards, choosers, dials and the
    // home's tiles drawn by the game, none of them in yet here).
    let _ = theme.color("Preview");
    let _ = theme.color("Editor.Audio.Rms");
    // Which design a window gets: short or narrow, the compact one.
    assert_eq!(screens::design_for(&*theme, [390.0, 844.0]), COMPACT);
    assert_eq!(screens::design_for(&*theme, [844.0, 390.0]), COMPACT);
    assert_eq!(screens::design_for(&*theme, [1280.0, 720.0]), DESIGN);
    // A CPU's level's stars (the room's screens).
    let stars = theme
        .component("Stars", &Spec::new([70.0, 12.0], "7"))
        .unwrap();
    assert_eq!(
        ddi_ui::stars::shown(&stars),
        ddi_ui::stars::fills(7),
        "two gold, three silver"
    );
    assert_eq!(
        crate::star_colors(),
        ["Star.Gold", "Star.Silver", "Star.Empty"].map(|n| theme.color(n).unwrap())
    );
    // The skill radar's colors (song select with its option On; the
    // walk's settings have it Off).
    for n in ["Radar.Panel", "Radar.Grid", "Radar.Fill", "Radar.Line"] {
        assert!(theme.color(n).is_some(), "{n}");
    }
    // How the play HUD's score counts (the renderer's, through the shell).
    let count = crate::score_count();
    assert_eq!(
        [count.catch_up, count.large, count.large_share],
        ["Count.Score.CatchUp", "Count.Score.Large", "Count.Score.LargeShare"]
            .map(|n| theme.metric(n).unwrap())
    );
    // A battle's attack colors (the play's lines of who attacks whom).
    assert_eq!(
        crate::attack_colors(),
        ["Attack.Line", "Attack.Glow"].map(|n| theme.color(n).unwrap())
    );
    // A room's stage's standings, their moves and their reorder (round
    // SR; the walk has no room).
    for n in ["Standing.Up", "Standing.Down", "Standing.Same"] {
        assert!(theme.color(n).is_some(), "{n}");
    }
    for n in ["Delay", "Award", "Count", "Pause", "Slide"] {
        assert!(theme.metric(&format!("Standing.{n}")).is_some(), "{n}");
    }
    // The results' offsets of a play kept before its notes' places in
    // the beat were (the walk's plays know theirs, and color by them).
    assert!(theme.color("Graph.Point").is_some());
    // The colors of a note's place in the beat (the editor's plates and
    // the results' offsets; the walk's plays have the commonest alone).
    for n in ["4", "8", "12", "16", "24", "32", "48", "64", "192"] {
        assert!(theme.color(&format!("Editor.Quant.{n}")).is_some(), "{n}");
    }
    // The results' By beat row Other's (the walk's plays have none).
    assert!(theme.color("Graph.Beat.Other").is_some());
    let used = theme.used();
    let keys = theme.keys();
    let unused: Vec<&String> = keys.difference(&used).collect();
    assert!(unused.is_empty(), "never read: {unused:?}");
    let missing: Vec<&String> = used.difference(&keys).collect();
    assert!(
        missing.is_empty(),
        "asked for, not in the file: {missing:?}"
    );
}

#[test]
fn the_screens_in_the_theme() {
    let theme = Rc::new(Infinito::new());
    let env = env(&theme);
    let state = env.state.clone();
    let mut h = harness([1280.0, 720.0], DESIGN);
    h.push(sample::select_screen(&env, None));
    h.run(0.5);
    let texts = h.texts();
    for t in [
        "SELECT MUSIC",
        "Some Things Must",
        "160",
        "2:26",
        "HARD",
        "595",
        "Steps by -YOSEFU-",
        "13",
    ] {
        assert!(texts.iter().any(|x| x == t), "no {t:?} in {texts:?}");
    }
    // The meter in its difficulty's color.
    let hard = parse_color("#e8584a").unwrap();
    let meter = h.ui.actor("Chart3").unwrap();
    let mut m = meter.clone();
    let mm = ddi_ui::widgets::part(&mut m, "Meter").unwrap();
    assert_eq!(mm.current().diffuse[0], hard);
    // Greyed rows say so.
    for _ in 0..3 {
        h.key("Tab", "Tab");
    }
    h.run(0.3);
    assert!(h.texts().iter().any(|t| t == "no Pump double charts"));
    let row = state.borrow().song.clone();
    assert!(!row.is_empty());
    h.key("Enter", "Enter");
    h.run(0.5);
    let texts = h.texts();
    assert!(texts.iter().any(|t| t == "96.77%"), "{texts:?}");
    assert!(texts.iter().any(|t| t.starts_with("mean −")), "{texts:?}");
    assert!(texts.iter().any(|t| t == "EX 1680 / 1785"), "{texts:?}");
}

#[test]
fn every_rulesets_grade_fits_before_the_score() {
    use ddi_ui::screens::results::{ResultsActions, ResultsScreen};
    let theme = Rc::new(Infinito::new());
    // The longest grades of every ruleset, and short ones.
    for grade in [
        "AAAA",
        "AAA",
        "AA+",
        "SS",
        "SA",
        "PF",
        "AP",
        "★★★★",
        "S+",
        "F",
        "E",
    ] {
        for score in ["100.00%", "1000000", "—"] {
            for (size, design) in [([1280.0, 720.0], DESIGN), ([844.0, 390.0], COMPACT)] {
                let mut data = sample::results();
                data.grade = grade.into();
                data.score = score.into();
                let mut h = Harness::new(DESIGN, size, 1.0, TextMode::Mirror);
                h.ui.set_design(design);
                h.push(ResultsScreen::new(
                    env(&theme),
                    data,
                    ResultsActions::default(),
                ));
                h.run(0.3);
                let g = h.ui.bounds("Grade").expect("grade");
                let s = h.ui.bounds("Score").expect("score");
                let col = h.ui.bounds("ScoreColumn").expect("column");
                // Measured at half an em a character here; the bold face is
                // about 0.58 em: room for that.
                let grade_right = g[0] + (g[2] - g[0]) * 1.16;
                assert!(grade_right <= s[0], "{grade} {score} {size:?}: {g:?} {s:?}");
                assert!(
                    s[2] <= col[2] + 1.0,
                    "{grade} {score} {size:?}: {s:?} {col:?}"
                );
            }
        }
    }
}

/// The selected row's active outline lies within the wheel, which clips
/// at its edges, as the row glides onto the line and at rest, in both
/// layouts (the maintainer saw its ring cut on its left, 2026-10-15).
#[test]
fn the_selected_rows_outline_lies_within_the_wheel() {
    let theme = Rc::new(Infinito::new());
    let env = env(&theme);
    let state = env.state.clone();
    for (size, design) in [([1280.0, 720.0], DESIGN), ([844.0, 390.0], COMPACT)] {
        let mut h = harness(size, design);
        h.push(sample::select_screen(&env, None));
        h.run(0.5);
        let mut checked = 0;
        for key in ["ArrowDown", "ArrowDown", "ArrowUp", "ArrowUp", "ArrowUp"] {
            h.key(key, key);
            // Every frame of the glide, and at rest.
            for f in 0..30 {
                h.frame(1.0 / 60.0);
                let st = state.borrow().clone();
                let [x, y, w, hh] = st.wheel;
                let Some(row) = st.selected_row else { continue };
                for part in ["ActiveOutline"] {
                    let Some([l, t, r, b]) = h.ui.bounds_of(&row, part) else {
                        continue;
                    };
                    assert!(
                        l >= x - 0.01 && r <= x + w + 0.01,
                        "{part} of {row} at {l}..{r}, wheel {x}..{}",
                        x + w
                    );
                    // Vertically, at rest: on the wheel's line, or
                    // scrolled into view.
                    if f == 29 {
                        assert!(t >= y - 0.01 && b <= y + hh + 0.01, "{part} {t}..{b}");
                    }
                    checked += 1;
                }
            }
        }
        assert!(checked > 100, "{checked}");
    }
}

/// The best on the ladder: its grade, score and lamp in the lamp's
/// color; and the footer's hints never run into its links.
#[test]
fn bests_and_the_footer_in_the_theme() {
    let theme = Rc::new(Infinito::new());
    let env = env(&theme);
    let mut h = harness([1280.0, 720.0], DESIGN);
    h.push(sample::select_screen(&env, None));
    h.run(0.5);
    let texts = h.texts();
    for t in ["AA", "96.12%", "FC"] {
        assert!(texts.iter().any(|x| x == t), "no {t:?} in {texts:?}");
    }
    let fc = parse_color("#4ea3f0").unwrap();
    let mut row = h.ui.actor("Chart3").unwrap().clone();
    let lamp = ddi_ui::widgets::part(&mut row, "Lamp").unwrap();
    assert_eq!(lamp.current().diffuse[0], fc);
    // Hints left, links right: apart.
    let last_hint = (0..8)
        .filter_map(|i| h.ui.bounds(&format!("Hint{i}")))
        .map(|b| b[2])
        .fold(0.0f32, f32::max);
    let first_link = [
        "Link.Manage",
        "Link.Add",
        "Link.Options",
        "Link.Calibrate",
        "Link.Credits",
        "Link.Source",
    ]
    .iter()
    .filter_map(|n| h.ui.bounds(n))
    .map(|b| b[0])
    .fold(f32::MAX, f32::min);
    assert!(last_hint + 8.0 < first_link, "{last_hint} {first_link}");
}

/// The import and manage dialogs, drawn in the theme without problems.
#[test]
fn the_dialogs_in_the_theme() {
    use ddi_ui::screens::data::{ImportReportView, ImportView, PackEntry};
    use ddi_ui::screens::select_dialogs::{ImportDialog, Manage, ManageDialog};
    use std::cell::RefCell;
    let theme = Rc::new(Infinito::new());
    let env = env(&theme);
    for (size, design) in [([1280.0, 720.0], DESIGN), ([844.0, 390.0], COMPACT)] {
        let mut h = harness(size, design);
        h.push(sample::select_screen(&env, None));
        h.run(0.3);
        let view = Rc::new(RefCell::new(ImportView {
            folders: true,
            report: Some(ImportReportView::Worded {
                summary: "Imported 3 songs.".into(),
                error: false,
                sections: vec![("Not imported".into(), vec!["A/B: no chart".into()])],
            }),
            ..Default::default()
        }));
        h.ui.push(ImportDialog::new(env.clone(), view, None));
        h.run(0.3);
        let texts = h.texts();
        for t in [
            "ADD SONGS",
            "Choose folder",
            "Imported 3 songs.",
            "A/B: no chart",
            "Store a chosen folder's songs in this browser",
        ] {
            assert!(texts.iter().any(|x| x == t), "no {t:?} in {texts:?}");
        }
        for n in ["PickFolder", "PickFiles", "Option.copy", "Close"] {
            let [l, t, r, b] = h.ui.bounds(n).unwrap_or_else(|| panic!("{n}"));
            assert!(
                l >= 0.0 && t >= 0.0 && r <= design[0] && b <= design[1],
                "{n}"
            );
        }
        h.ui.push(ManageDialog::new(
            env.clone(),
            Manage::Pack {
                pack: PackEntry {
                    name: Some("My Pack".into()),
                    removable: true,
                    rereadable: true,
                    banner: None,
                },
                songs: 3,
            },
            None,
            false,
        ));
        h.run(0.3);
        assert!(h.texts().iter().any(|t| t == "My Pack"));
        assert!(h.ui.problems().is_empty(), "{:?}", h.ui.problems());
    }
}

/// A flick across the wheel leaves no gap on its line: the selected
/// row's room closes while rows rush past and opens as it settles.
#[test]
fn a_flick_leaves_no_gap_on_the_wheels_line() {
    let theme = Rc::new(Infinito::new());
    let env = env(&theme);
    let state = env.state.clone();
    let mut h = harness([1280.0, 720.0], DESIGN);
    h.push(sample::select_screen(&env, None));
    h.run(0.5);
    let gap = theme.metric("Select.Wheel.Gap").unwrap();
    let [x, y, w, hh] = state.borrow().wheel;
    let line = y + hh / 2.0;
    let mut worst: f32 = 0.0;
    let mut frames = 0;
    for dir in [-1.0f32, 1.0] {
        let from = [x + w / 2.0, line + dir * 200.0];
        let to = [x + w / 2.0, line - dir * 200.0];
        h.drag(PointerKind::Touch, from, to, 0.08, 4);
        for _ in 0..90 {
            h.frame(1.0 / 60.0);
            frames += 1;
            let Some(Kind::Frame(rows)) = h.ui.actor("Wheel.Items").map(|a| a.kind.clone()) else {
                panic!("no wheel");
            };
            let mut plates: Vec<[f32; 4]> = rows
                .iter()
                .filter(|r| r.visible)
                .filter_map(|r| h.ui.bounds_of(&r.name, "Plate"))
                .filter(|b| b[3] > line - 150.0 && b[1] < line + 150.0)
                .collect();
            plates.sort_by(|a, b| a[1].total_cmp(&b[1]));
            for p in plates.windows(2) {
                let g = p[1][1] - p[0][3];
                if g > gap + 6.0 {
                    eprintln!(
                        "frame {frames}: gap {g} between {:?} and {:?}; selected {:?}",
                        p[0],
                        p[1],
                        state.borrow().selected_row
                    );
                }
                worst = worst.max(g);
            }
        }
    }
    assert!(frames > 100);
    assert!(
        worst <= gap + 6.0,
        "a gap of {worst} on the line (rows {gap} apart)"
    );
}

/// The song's one picture (`SongCover`): its jacket, whole over its own
/// blurred copy, its CD title in the square's corner; without a jacket its
/// banner whole over the banner's blurred copy; with neither, the title
/// plate.
#[test]
fn the_cover_square_shows_the_jacket_else_the_banner_else_the_title() {
    use ddi_ui::screens::select::SelectScreen;
    let theme = Rc::new(Infinito::new());
    let env = env(&theme);
    let mut d = sample::select();
    let song = d
        .songs
        .iter_mut()
        .find(|s| s.id == "some-things-must")
        .unwrap();
    song.jacket = Some("songs/some-things-must/jacket.png".into());
    song.cd_title = Some("songs/some-things-must/cd.png".into());
    let shown = |d: &ddi_ui::screens::data::SelectData, id: &str| {
        let mut h = harness([1280.0, 720.0], DESIGN);
        h.push(SelectScreen::new(
            env.clone(),
            d.clone(),
            Some(id),
            Rc::new(|_, _, _: &Env, _| {}),
            Rc::new(|_, _| {}),
        ));
        h.run(0.6);
        let mut info = h.actor("Info").clone();
        let mut source = |name: &str| -> Option<(String, bool)> {
            let a = ddi_ui::widgets::part(&mut info, name).expect(name);
            let Kind::Sprite(s) = &a.kind else {
                panic!("{name}")
            };
            a.visible
                .then(|| h.ui.texture_source(s.texture))
                .flatten()
                .map(|t| (t.source.to_string(), t.blurred))
        };
        let art = source("CoverArt");
        let blur = source("CoverBlur");
        let cd = source("CdTitle");
        let plate = ddi_ui::widgets::part(&mut info, "CoverPlaceholder").is_some_and(|p| p.visible);
        let cover = h.ui.bounds_of("Info", "Cover").unwrap();
        (art, blur, cd, plate, cover)
    };
    let jacket = "songs/some-things-must/jacket.png".to_string();
    let (art, blur, cd, plate, cover) = shown(&d, "some-things-must");
    assert_eq!(art, Some((jacket.clone(), false)));
    assert_eq!(blur, Some((jacket, true)));
    assert_eq!(cd.map(|c| c.0).as_deref(), Some("songs/some-things-must/cd.png"));
    assert!(!plate);
    // A square, 256 at the design's size.
    assert!(((cover[2] - cover[0]) - 256.0).abs() < 0.5, "{cover:?}");
    assert!(((cover[2] - cover[0]) - (cover[3] - cover[1])).abs() < 0.5);
    // A banner only: the banner whole over its blurred copy.
    let (art, blur, cd, plate, _) = shown(&d, "sweeteners");
    let banner = "songs/sweeteners/banner.jpg".to_string();
    assert_eq!(art, Some((banner.clone(), false)));
    assert_eq!(blur, Some((banner, true)));
    assert_eq!(cd, None);
    assert!(!plate);
    // Neither: the title plate.
    let id = d.songs.iter().find(|s| s.banner.is_none() && s.jacket.is_none()).unwrap().id.clone();
    let (art, blur, _, plate, _) = shown(&d, &id);
    assert_eq!((art, blur), (None, None));
    assert!(plate);
}

/// The shell's preview movie plays inside the cover square, whole, over
/// the still's blurred copy, while it names the song shown; the still
/// again when it stops or the selection moves on.
#[test]
fn the_preview_movie_plays_in_the_cover_square_while_the_shell_draws_it() {
    use ddi_actor::Fit;
    use ddi_ui::screens::select::{
        FEED, Feed, PREVIEW_MOVIE, SelectCall, SelectScreen, SharedFeed,
    };
    let theme = Rc::new(Infinito::new());
    let env = env(&theme);
    let data = sample::select();
    let feed: SharedFeed = Rc::new(std::cell::RefCell::new(Feed::default()));
    let calls = Rc::new(std::cell::RefCell::new(Vec::new()));
    let mut h = harness([1280.0, 720.0], DESIGN);
    let told = calls.clone();
    h.push(
        SelectScreen::new(
            env.clone(),
            data.clone(),
            Some("some-things-must"),
            Rc::new(|_, _, _: &Env, _| {}),
            Rc::new(|_, _| {}),
        )
        .with_shell(
            Rc::new(move |c: SelectCall, _: &mut ddi_ui::Cx| told.borrow_mut().push(c)),
            feed.clone(),
        ),
    );
    h.run(0.6);
    // What the square shows at rest: the movie over the art where it has
    // faded in (`CoverMovie`), else the art.
    let shown = |h: &Harness| -> Option<(String, Fit)> {
        let mut info = h.actor("Info").clone();
        for name in ["CoverMovie", "CoverArt"] {
            let a = ddi_ui::widgets::part(&mut info, name).expect("the art");
            let Kind::Sprite(s) = &a.kind else {
                panic!("{name}")
            };
            if a.visible && a.current().diffuse[0][3] > 0.99 {
                return h.ui.texture_source(s.texture).map(|t| (t.source.to_string(), s.fit));
            }
        }
        None
    };
    let first = env.state.borrow().song_id.clone();
    let still = shown(&h).expect("the song's banner");
    assert_ne!(still.0, PREVIEW_MOVIE);
    assert_eq!(still.1, Fit::Contain);
    let tell = |h: &mut Harness, song: Option<&str>| {
        feed.borrow_mut().preview_movie = Some(song.map(str::to_string));
        h.ui.broadcast(ddi_ui::Message::new(FEED));
        // Past the movie's fade (0.25 s).
        h.run(0.4);
    };
    // The movie of another song changes nothing here.
    tell(&mut h, Some("another"));
    assert_eq!(shown(&h), Some(still.clone()));
    tell(&mut h, Some(&first));
    assert_eq!(shown(&h), Some((PREVIEW_MOVIE.to_string(), Fit::Contain)));
    // Stopped: the still again.
    tell(&mut h, None);
    assert_eq!(shown(&h), Some(still.clone()));
    // Shown, then the selection moves on: the next song's still (the
    // shell is told, and stops the movie).
    tell(&mut h, Some(&first));
    calls.borrow_mut().clear();
    h.key("ArrowDown", "ArrowDown");
    h.run(0.6);
    let now = env.state.borrow().song_id.clone();
    assert_ne!(now, first);
    assert!(
        calls
            .borrow()
            .iter()
            .any(|c| matches!(c, SelectCall::Selected { song: Some(s), .. } if *s == now)),
        "{:?}",
        calls.borrow()
    );
    assert_ne!(shown(&h).map(|b| b.0).as_deref(), Some(PREVIEW_MOVIE));
}

/// Many styles: the tabs never run into the wheel; named charts by name;
/// packs say how many songs match.
#[test]
fn many_styles_named_charts_and_counts_in_the_theme() {
    use ddi_ui::screens::data::{ChartEntry, StyleDef};
    use ddi_ui::screens::select::SelectScreen;
    let theme = Rc::new(Infinito::new());
    let env = env(&theme);
    let state = env.state.clone();
    let mut d = sample::select();
    let first_new = d.styles.len();
    for i in 0..6 {
        d.styles.push(StyleDef {
            id: format!("danoni-{i}"),
            name: format!("{} keys", 5 + i),
        });
    }
    let song = d
        .songs
        .iter_mut()
        .find(|s| s.id == "some-things-must")
        .unwrap();
    song.charts.push(ChartEntry {
        style: "dance-single".into(),
        difficulty: ddi_ui::screens::data::Difficulty::Edit,
        meter: 0,
        name: "Hyper Edit".into(),
        index: 40,
        ..Default::default()
    });
    for (i, st) in d.styles.clone().iter().skip(first_new).enumerate() {
        song.charts.push(ChartEntry {
            style: st.id.clone(),
            difficulty: ddi_ui::screens::data::Difficulty::Hard,
            meter: 5,
            index: 50 + i,
            ..Default::default()
        });
    }
    let mut h = harness([1280.0, 720.0], DESIGN);
    h.push(SelectScreen::new(
        env.clone(),
        d,
        Some("some-things-must"),
        Rc::new(|_, _, _: &Env, _| {}),
        Rc::new(|_, _| {}),
    ));
    h.run(0.5);
    let wheel_left = state.borrow().wheel[0];
    for _ in 0..12 {
        for i in 0..12 {
            if let Some(b) = h.ui.bounds(&format!("Tab{i}")) {
                assert!(
                    b[2] < wheel_left - 8.0,
                    "Tab{i} reaches {} (wheel at {wheel_left})",
                    b[2]
                );
            }
        }
        h.key("Tab", "Tab");
        h.run(0.2);
    }
    for _ in 0..12 {
        if state.borrow().style == "Single" {
            break;
        }
        h.key("Tab", "Tab");
        h.run(0.2);
    }
    let texts = h.texts();
    // A named chart without a number is its button's name.
    assert!(texts.iter().any(|t| t.starts_with("Hyper E") || t == "HYPER EDIT"), "{texts:?}");
    // A search: the packs' counts.
    h.key("Slash", "/");
    h.sync("some", [4, 4], None);
    h.run(0.3);
    let texts = h.texts();
    assert!(
        texts.iter().any(|t| t.ends_with(" of 4 songs")),
        "{texts:?}"
    );
}

/// The import dialog's toggles take a tap anywhere on their row; its
/// report's rows are text alone.
#[test]
fn import_toggles_and_report_rows_in_the_theme() {
    use ddi_ui::screens::data::{ImportReportView, ImportView};
    use ddi_ui::screens::select::SelectCall;
    use ddi_ui::screens::select_dialogs::ImportDialog;
    use std::cell::RefCell;
    let theme = Rc::new(Infinito::new());
    let env = env(&theme);
    let mut h = harness([1280.0, 720.0], DESIGN);
    h.push(sample::select_screen(&env, None));
    h.run(0.3);
    let view = Rc::new(RefCell::new(ImportView {
        folders: true,
        report: Some(ImportReportView::Worded {
            summary: "Imported 3 songs.".into(),
            error: false,
            sections: vec![(
                "Imported with problems".into(),
                vec![format!("Pack/Song: {}", "a long reason ".repeat(12))],
            )],
        }),
        ..Default::default()
    }));
    let calls: Rc<RefCell<Vec<SelectCall>>> = Rc::default();
    let c = calls.clone();
    h.ui.push(ImportDialog::new(
        env.clone(),
        view,
        Some(Rc::new(move |call, _| c.borrow_mut().push(call))),
    ));
    h.run(0.3);
    // The middle of the row.
    let [l, t, r, b] = h.ui.bounds("Option.videos").unwrap();
    h.tap_at(PointerKind::Mouse, [(l + r) / 2.0, (t + b) / 2.0]);
    assert!(
        calls
            .borrow()
            .contains(&SelectCall::ImportOption("videos".into(), true)),
        "{:?}",
        calls.borrow()
    );
    // Keys go up to the buttons, down the options, through the report to
    // Close, and back up.
    for _ in 0..12 {
        h.key("ArrowUp", "ArrowUp");
        h.run(0.1);
    }
    assert_eq!(h.ui.focused(), Some("PickFolder"));
    h.key("ArrowRight", "ArrowRight");
    h.run(0.1);
    assert_eq!(h.ui.focused(), Some("PickFiles"));
    let mut seen = Vec::new();
    for _ in 0..12 {
        h.key("ArrowDown", "ArrowDown");
        h.run(0.1);
        seen.push(h.ui.focused().unwrap_or("").to_string());
    }
    assert_eq!(
        &seen[..4],
        ["Option.copy", "Option.videos", "Option.details", "Report"],
        "{seen:?}"
    );
    assert_eq!(seen.last().map(String::as_str), Some("Close"), "{seen:?}");
    for _ in 0..12 {
        h.key("ArrowUp", "ArrowUp");
        h.run(0.1);
    }
    assert!(
        h.ui.focused().is_some_and(|f| f.starts_with("Pick")),
        "{:?}",
        h.ui.focused()
    );
    // The long line wrapped over rows, none with a banner box.
    let rows: Vec<String> = h
        .texts()
        .into_iter()
        .filter(|t| t.contains("reason"))
        .collect();
    assert!(rows.len() >= 2, "{rows:?}");
    if let Some(Kind::Frame(items)) = h.ui.actor("Report.Items").map(|a| a.kind.clone()) {
        for r in items {
            let mut n = Vec::new();
            names(&r, &mut n);
            assert!(
                !n.iter().any(|x| x == "BannerBack" || x == "Banner"),
                "{n:?}"
            );
        }
    } else {
        panic!("no report");
    }
}

/// Settings' cards at every size (round ST2): every card reachable and
/// shown inside the cards' room when focused, what it does whole in its
/// panel; the Preview over the whole area, its field inside it.
#[test]
fn options_fit_every_size() {
    let theme = Rc::new(Infinito::new());
    let env = env(&theme);
    let state = env.state.clone();
    for (size, design) in [
        ([1280.0, 720.0], DESIGN),
        ([844.0, 390.0], COMPACT),
        ([390.0, 844.0], COMPACT),
    ] {
        let mut h = harness(size, design);
        h.push(sample::options_section_screen(&env, None));
        h.run(0.5);
        let vp = h.ui.viewport().screen;
        let inside = |b: [f32; 4], outer: [f32; 4], what: &str| {
            assert!(
                b[0] >= outer[0] - 1.0
                    && b[1] >= outer[1] - 1.0
                    && b[2] <= outer[2] + 1.0
                    && b[3] <= outer[3] + 1.0,
                "{size:?} {what}: {b:?} not in {outer:?}"
            );
        };
        let screen = [0.0, 0.0, vp.width, vp.height];
        for name in ["Description", "RowsClip", "Sections"] {
            let b =
                h.ui.bounds(name)
                    .unwrap_or_else(|| panic!("{size:?} {name}"));
            inside(b, screen, name);
        }
        let sections = state.borrow().option_rows.len();
        assert!(sections > 0);
        for _ in 0..10 {
            let rows = state.borrow().option_rows.clone();
            let clip = h.ui.bounds("RowsClip").unwrap();
            for (i, id) in rows.iter().enumerate() {
                if i > 0 {
                    h.key("ArrowRight", "ArrowRight");
                }
                h.run(0.02);
                assert_eq!(&state.borrow().option_id, id);
                let card = h.ui.bounds(&format!("Option{i}")).unwrap();
                inside(
                    card,
                    [clip[0] - 6.0, clip[1] - 6.0, clip[2] + 6.0, clip[3] + 6.0],
                    id,
                );
                // What it does, whole, inside its panel.
                let panel = h.ui.bounds("Description").unwrap();
                for k in 0..12 {
                    let Some(a) = h.ui.actor(&format!("Description.Line{k}")) else {
                        break;
                    };
                    if let Kind::Text(t) = &a.kind {
                        assert!(!t.text().ends_with('…'), "{size:?} {id}: {:?}", t.text());
                    }
                    let b = h.ui.bounds(&format!("Description.Line{k}")).unwrap();
                    inside(b, panel, &format!("{id} description line {k}"));
                }
            }
            h.key("Tab", "Tab");
            h.run(0.05);
        }
        // The compact tab strip: the chosen tab shows.
        let s = state.borrow().section.clone();
        let ids: Vec<String> = sample::options(0)
            .sections
            .iter()
            .map(|x| x.id.clone())
            .collect();
        let i = ids.iter().position(|n| *n == s).unwrap();
        let tab = h.ui.bounds(&format!("Section{i}")).unwrap();
        inside(tab, screen, "the chosen section");
        // No preview drawn beside the cards; P shows it over the area.
        assert!(state.borrow().preview.is_none(), "{size:?}");
        h.key("KeyP", "p");
        h.run(0.3);
        assert!(state.borrow().preview.is_some(), "{size:?}");
        let pane = h.ui.bounds("PreviewPane.Panel").unwrap();
        inside(pane, screen, "the preview");
        inside(h.ui.bounds("Preview.Field").unwrap(), pane, "the preview's field");
        h.key("Escape", "Escape");
        h.run(0.3);
        assert!(state.borrow().preview.is_none(), "{size:?}");
    }
}

/// The credits and calibration's menu at every size: every link and
/// button inside the column and the screen.
#[test]
fn pages_fit_every_size() {
    let theme = Rc::new(Infinito::new());
    let env = env(&theme);
    let state = env.state.clone();
    for (size, design) in [
        ([1280.0, 720.0], DESIGN),
        ([844.0, 390.0], COMPACT),
        ([390.0, 844.0], COMPACT),
    ] {
        for page in ["credits", "calibration"] {
            let mut h = harness(size, design);
            match page {
                "credits" => h.push(sample::credits_page(&env, &screens::credits::sample())),
                _ => h.push(sample::calibration_screen(&env)),
            }
            h.run(0.4);
            let vp = h.ui.viewport().screen;
            let screen = [0.0, 0.0, vp.width, vp.height];
            let column = h.ui.bounds("Column").unwrap();
            let inside = |b: [f32; 4], o: [f32; 4], what: &str| {
                assert!(
                    b[0] >= o[0] - 1.0 && b[2] <= o[2] + 1.0,
                    "{size:?} {page} {what}: {b:?} not in {o:?}"
                );
            };
            inside(column, screen, "column");
            let n = state.borrow().page_items.len();
            assert!(n > 0);
            for i in 0..n {
                // Each one scrolled into view in turn.
                h.key("ArrowDown", "ArrowDown");
                h.run(0.02);
                if let Some(b) = h.ui.bounds(&format!("Item{i}")) {
                    inside(b, column, &format!("Item{i}"));
                }
            }
            assert!(state.borrow().page_height > 200.0);
        }
    }
}

#[test]
fn page_links_take_taps_upright() {
    let theme = Rc::new(Infinito::new());
    let env = env(&theme);
    let mut h = harness([390.0, 844.0], COMPACT);
    h.push(sample::credits_page(&env, &screens::credits::sample()));
    h.run(0.4);
    let r = h.tap(PointerKind::Touch, "Item0");
    assert!(
        r.iter().any(|q| matches!(q, ddi_ui::UiRequest::OpenUrl(_))),
        "{r:?} {:?}",
        h.ui.bounds("Item0")
    );
}

#[test]
fn options_sections_take_taps() {
    let theme = Rc::new(Infinito::new());
    let env = env(&theme);
    let state = env.state.clone();
    let mut h = harness([1280.0, 720.0], DESIGN);
    h.push(sample::options_section_screen(&env, None));
    h.run(0.5);
    h.tap(PointerKind::Mouse, "Section5");
    h.run(0.1);
    assert_eq!(
        state.borrow().section,
        "Multiplayer",
        "{:?}",
        h.ui.bounds("Section5")
    );
}

/// The results at every size: on a phone one column (two sideways)
/// scrolling between the bar and the buttons, nothing past the screen's
/// sides, the end reachable by keys.
#[test]
fn results_fit_every_size() {
    let theme = Rc::new(Infinito::new());
    let env = env(&theme);
    let state = env.state.clone();
    for (size, design) in [
        ([1280.0, 720.0], DESIGN),
        ([844.0, 390.0], COMPACT),
        ([390.0, 844.0], COMPACT),
    ] {
        let mut h = harness(size, design);
        h.push(sample::results_screen(&env));
        h.run(1.0);
        let vp = h.ui.viewport().screen;
        let inside = |b: [f32; 4], o: [f32; 4], what: &str| {
            assert!(
                b[0] >= o[0] - 1.0
                    && b[2] <= o[2] + 1.0
                    && b[1] >= o[1] - 1.0
                    && b[3] <= o[3] + 1.0,
                "{size:?} {what}: {b:?} not in {o:?}"
            );
        };
        let screen = [0.0, 0.0, vp.width, vp.height];
        for n in ["SongList", "Retry", "OffsetDown", "OffsetUp"] {
            let b = h.ui.bounds(n).unwrap_or_else(|| panic!("{size:?} {n}"));
            inside(b, screen, n);
        }
        let compact = state.borrow().compact;
        assert_eq!(compact, design == COMPACT, "{size:?}");
        if compact {
            let clip = h.ui.bounds("ResultsClip").unwrap();
            let sides = [clip[0], f32::MIN, clip[2], f32::MAX];
            for n in ["ScoreColumn", "Judgement0", "Panel.Timing"] {
                if let Some(b) = h.ui.bounds(n) {
                    inside(b, sides, n);
                }
            }
            // The buttons stay below the column.
            assert!(h.ui.bounds("SongList").unwrap()[1] >= clip[3] - 1.0);
            // Down to the end: the last thing shows.
            for _ in 0..30 {
                h.key("ArrowDown", "ArrowDown");
                h.run(0.02);
            }
            assert!(state.borrow().scroll > 0.0, "{size:?}");
            let content = h.ui.bounds("ResultsContent").unwrap();
            assert!(
                content[3] <= clip[3] + 20.0,
                "{size:?} {content:?} {clip:?}"
            );
        }
    }
}

#[test]
fn the_prompt_fits_every_size_at_every_step() {
    use screens::prompt::PromptStep;
    let theme = Rc::new(Infinito::new());
    let env = env(&theme);
    let steps = [
        (PromptStep::Ready, vec!["Start", "Back"]),
        (
            PromptStep::Access {
                folder: "A pack with a rather long folder name (2026)".into(),
                refused: Some("Reading the folder was not allowed.".into()),
            },
            vec!["Allow", "Back"],
        ),
        (PromptStep::Interrupted, vec!["Retry", "Back"]),
        (
            PromptStep::Card {
                heading: "+12.4 ms ≈ 0.74 frames at 60 Hz".into(),
                lines: vec![
                    ("34 hits (8 warm-up/adaptation ignored, 2 extremes trimmed) · 0 missed · residual σ 4.1 ms · 95% CI ±1.6 ms".into(), "Muted".into()),
                    ("Converged after 2 adjustments: the remaining error (+0.4 ms ± 1.6) is within noise. Saving adds +12.4 ms to the visual offset, so these hits count as on time.".into(), "Text".into()),
                    ("offsets in effect: audio +0 ms · visual +0 ms".into(), "Muted".into()),
                ],
                actions: vec![
                    ("save".into(), "Save to the visual offset".into()),
                    ("again".into(), "Again".into()),
                    ("next".into(), "Next: sound only".into()),
                    ("done".into(), "Done".into()),
                ],
            },
            vec!["Action.save", "Action.again", "Action.next", "Action.done"],
        ),
        (
            PromptStep::Error("song failed to load: no music file".into()),
            vec!["Back"],
        ),
    ];
    for (size, design) in [
        ([1280.0, 720.0], DESIGN),
        ([844.0, 390.0], COMPACT),
        ([390.0, 844.0], COMPACT),
        ([360.0, 740.0], COMPACT),
    ] {
        for (step, buttons) in &steps {
            let mut h = harness(size, design);
            h.push(sample::prompt_screen(&env, step.clone()));
            h.run(0.3);
            let vp = h.ui.viewport().screen;
            let card = h.ui.bounds("Card").unwrap();
            assert!(
                card[0] >= -1.0
                    && card[1] >= -1.0
                    && card[2] <= vp.width + 1.0
                    && card[3] <= vp.height + 1.0,
                "{size:?} {step:?}: {card:?} in {vp:?}"
            );
            for b in buttons {
                let r =
                    h.ui.bounds(b)
                        .unwrap_or_else(|| panic!("{size:?} {step:?}: no {b}"));
                assert!(
                    r[0] >= card[0] - 1.0
                        && r[2] <= card[2] + 1.0
                        && r[1] >= card[1] - 1.0
                        && r[3] <= card[3] + 1.0,
                    "{size:?} {step:?} {b}: {r:?} in {card:?}"
                );
            }
            // Text stays inside the card, and the picture is drawn.
            for n in ["SongTitle", "Status0"]
                .into_iter()
                .filter(|n| *n != "Status0" || *step != PromptStep::Ready)
            {
                let r =
                    h.ui.bounds(n)
                        .unwrap_or_else(|| panic!("{size:?} {step:?}: no {n}"));
                assert!(
                    r[0] >= card[0] - 1.0 && r[2] <= card[2] + 1.0,
                    "{size:?} {step:?} {n}: {r:?} in {card:?}"
                );
            }
            assert!(h.ui.actor("Picture").is_some());
            // The play options, on the card (Start offered).
            if *step == PromptStep::Ready {
                assert!(h.ui.actor("BindingKey0").is_some());
                assert!(h.ui.actor("Tab.Controls").is_none());
                assert!(h.ui.actor("Status0").is_none());
                let card = h.ui.bounds("Card").unwrap();
                for n in ["Opt.speed.Light", "Opt.noteskin.Light", "Opt.noteskin.Up"] {
                    let r = h.ui.bounds(n).unwrap_or_else(|| panic!("{size:?}: no {n}"));
                    assert!(
                        r[0] >= card[0] - 1.0
                            && r[2] <= card[2] + 1.0
                            && r[1] >= card[1] - 1.0
                            && r[3] <= card[3] + 1.0,
                        "{size:?} {n}: {r:?} in {card:?}"
                    );
                }
            }
            // Readable on a phone: CSS pixels of the status line and the
            // buttons.
            let css = |r: [f32; 4]| (r[3] - r[1]) * size[0] / vp.width;
            if let Some(r) = h.ui.bounds("Status0") {
                let status = css(r);
                assert!(status >= 12.0, "{size:?} {step:?}: status {status} CSS px");
            }
            for b in buttons {
                let px = css(h.ui.bounds(b).unwrap());
                assert!(px >= 30.0, "{size:?} {step:?} {b}: {px} CSS px");
            }
        }
        // The loading screen: no card, its label on the screen.
        let mut h = harness(size, design);
        h.push(sample::prompt_screen(&env, PromptStep::Loading));
        h.run(0.6);
        let vp = h.ui.viewport().screen;
        assert!(h.ui.bounds("Card").is_none(), "{size:?}");
        for n in ["LoadingText", "LoadingDot2"] {
            let r = h.ui.bounds(n).unwrap_or_else(|| panic!("{size:?}: no {n}"));
            assert!(
                r[0] >= 0.0 && r[1] >= 0.0 && r[2] <= vp.width && r[3] <= vp.height,
                "{size:?} {n}: {r:?} in {vp:?}"
            );
        }
    }
}

#[test]
fn song_select_fits_upright_phones() {
    let theme = Rc::new(Infinito::new());
    let env = env(&theme);
    let state = env.state.clone();
    for size in [[390.0, 844.0], [360.0, 740.0]] {
        let mut h = harness(size, COMPACT);
        h.push(sample::select_screen(&env, None));
        h.run(0.6);
        assert!(state.borrow().compact, "{size:?}");
        let vp = h.ui.viewport().screen;
        let b = |n: &str| h.ui.bounds(n).unwrap_or_else(|| panic!("{size:?} {n}"));
        let inside = |r: [f32; 4], what: &str| {
            assert!(
                r[0] >= -1.0 && r[1] >= -1.0 && r[2] <= vp.width + 1.0 && r[3] <= vp.height + 1.0,
                "{size:?} {what}: {r:?} not in {vp:?}"
            );
        };
        let apart = |a: [f32; 4], b: [f32; 4], what: &str| {
            let overlap =
                a[0] < b[2] - 1.0 && b[0] < a[2] - 1.0 && a[1] < b[3] - 1.0 && b[1] < a[3] - 1.0;
            assert!(!overlap, "{size:?} {what}: {a:?} and {b:?} overlap");
        };
        let bar = ["Back", "PackTitle", "AddIcon", "SearchIcon", "More"];
        for n in bar {
            inside(b(n), n);
        }
        for w in bar.windows(2) {
            apart(b(w[0]), b(w[1]), &format!("{} {}", w[0], w[1]));
        }
        let (info, style, wheel, play) = (b("Info"), b("StyleButton"), b("Wheel"), b("Play"));
        for (r, n) in [
            (info, "Info"),
            (style, "StyleButton"),
            (wheel, "Wheel"),
            (play, "Play"),
        ] {
            inside(r, n);
        }
        let charts = b("Charts");
        // Top to bottom: the song, its style, its charts, the wheel, Play.
        assert!(
            info[3] <= style[1] + 1.0,
            "{size:?} info {info:?} style {style:?}"
        );
        assert!(
            style[3] <= charts[1] + 1.0,
            "{size:?} style {style:?} charts {charts:?}"
        );
        assert!(
            charts[3] <= wheel[1] + 1.0,
            "{size:?} charts {charts:?} wheel {wheel:?}"
        );
        assert!(
            wheel[3] <= play[1] + 1.0,
            "{size:?} wheel {wheel:?} play {play:?}"
        );
        // Play within the thumb's reach, the wheel using the height.
        assert!(play[1] > vp.height * 0.85, "{size:?} play {play:?}");
        assert!(
            wheel[3] - wheel[1] > vp.height * 0.4,
            "{size:?} wheel {wheel:?}"
        );
        // Text a phone can read: the title 14 CSS pixels at least.
        let css = |r: [f32; 4]| (r[3] - r[1]) * size[0] / vp.width;
        assert!(css(b("Play")) >= 44.0, "{size:?} play {} CSS px", css(play));
        assert!(
            css(b("Chart0")) >= 36.0,
            "{size:?} chart {} CSS px",
            css(b("Chart0"))
        );
    }
}

#[test]
fn song_select_upright_by_touch_keys_and_pad() {
    let theme = Rc::new(Infinito::new());
    let env = env(&theme);
    let state = env.state.clone();
    let mut h = harness([390.0, 844.0], COMPACT);
    // Every song in the open pack, so the list runs past the screen.
    let mut d = sample::select();
    for song in &mut d.songs {
        song.pack = None;
    }
    h.push(ddi_ui::screens::select::SelectScreen::new(
        env.clone(),
        d,
        Some("some-things-must"),
        Rc::new(|_, _, _: &Env, _| {}),
        Rc::new(|_, _| {}),
    ));
    h.run(0.6);
    // Keys: single Down moves the wheel, double Left changes the chart.
    let song = state.borrow().song.clone();
    h.key("ArrowDown", "ArrowDown");
    h.run(0.5);
    assert_ne!(state.borrow().song, song);
    let chart = state.borrow().chart.clone();
    h.key("ArrowLeft", "ArrowLeft");
    h.run(0.08);
    h.key("ArrowLeft", "ArrowLeft");
    h.run(0.2);
    assert_ne!(state.borrow().chart, chart);
    // A pad's Up goes back up the wheel.
    h.pad(ddi_ui::MenuAction::Up, true);
    h.pad(ddi_ui::MenuAction::Up, false);
    h.run(0.3);
    assert_eq!(state.borrow().song, song);
    // A tap on a chart picks it; a tap on a row selects it.
    h.tap(ddi_ui::PointerKind::Touch, "Chart0");
    h.run(0.2);
    let picked = state.borrow().chart.clone();
    h.tap(ddi_ui::PointerKind::Touch, "Chart1");
    h.run(0.2);
    assert_ne!(state.borrow().chart, picked);
    // A flick up the wheel moves it as far as the finger and on (a pack
    // opened first, so the list is longer than the screen).
    let wheel = h.ui.bounds("Wheel").unwrap();
    let x = (wheel[0] + wheel[2]) / 2.0;
    let before = (h.texts(), state.borrow().scroll);
    // From the list's foot on the screen (its rows run on below it) to
    // its head.
    let [_, wy, _, wh] = state.borrow().wheel;
    let k = 390.0 / 480.0;
    let (foot, head) = ((wy + wh - 20.0) * k, (wy + 20.0) * k);
    let _ = wheel;
    h.drag(ddi_ui::PointerKind::Touch, [x, foot], [x, head], 0.12, 6);
    h.run(1.5);
    assert_ne!((h.texts(), state.borrow().scroll), before, "a flick scrolls the wheel");
    // A tap on a row selects it (a song's, or a pack's header).
    let before = (
        state.borrow().song_id.clone(),
        state.borrow().header.clone(),
    );
    let rows: Vec<String> = (0..40)
        .map(|k| format!("Wheel#{k}"))
        .filter(|n| {
            h.ui.visible_bounds(n)
                .is_some_and(|r| r[1] > wheel[1] + 40.0)
        })
        .collect();
    assert!(rows.len() > 6, "{rows:?}");
    h.run(3.0);
    let mut changed = false;
    for row in [&rows[2], &rows[5]] {
        h.tap(ddi_ui::PointerKind::Touch, row);
        h.run(0.4);
        let after = (
            state.borrow().song_id.clone(),
            state.borrow().header.clone(),
        );
        changed |= after != before;
    }
    assert!(
        changed,
        "a tap on a row selects it: {before:?}, {}",
        state.borrow().status
    );
}

#[test]
fn pack_cover_headers_recycle_without_leaking_art_or_title_insets() {
    use ddi_ui::screens::data::PackEntry;
    use ddi_ui::screens::select::{FEED, Feed, SelectScreen, SharedFeed};
    for (size, design) in [([1280.0, 720.0], DESIGN), ([390.0, 844.0], COMPACT)] {
        let theme = Rc::new(Infinito::new());
        let env = env(&theme);
        let mut data = sample::select();
        data.packs.push(PackEntry {
            name: None,
            banner: Some("pack-cover.png".into()),
            ..Default::default()
        });
        let feed: SharedFeed = Rc::new(std::cell::RefCell::new(Feed::default()));
        let mut h = harness(size, design);
        h.push(
            SelectScreen::new(
                env,
                data.clone(),
                None,
                Rc::new(|_, _, _, _| {}),
                Rc::new(|_, _| {}),
            )
            .with_shell(Rc::new(|_, _| {}), feed.clone()),
        );
        h.run(0.5);
        let cover =
            h.ui.actor("Wheel.Items")
                .unwrap()
                .children()
                .iter()
                .find_map(|row| {
                    let mut row = row.clone();
                    ddi_ui::widgets::part(&mut row, "Cover")
                        .filter(|a| a.visible)
                        .cloned()
                })
                .expect("a pack cover");
        let Kind::Sprite(sprite) = cover.kind else {
            panic!("not a sprite")
        };
        assert_eq!(
            h.ui.texture_source(sprite.texture).unwrap().source.as_ref(),
            "pack-cover.png"
        );
        data.packs[0].banner = None;
        feed.borrow_mut().data = Some(data);
        h.ui.broadcast(ddi_ui::Message::new(FEED));
        h.run(0.5);
        for row in h.ui.actor("Wheel.Items").unwrap().children() {
            let mut row = row.clone();
            if let Some(cover) = ddi_ui::widgets::part(&mut row, "Cover") {
                assert!(!cover.visible);
                assert_eq!(
                    ddi_ui::widgets::part(&mut row, "Title")
                        .unwrap()
                        .current()
                        .pos[0],
                    38.0
                );
            }
        }
        assert!(h.ui.problems().is_empty(), "{:?}", h.ui.problems());
    }
}

/// The header's wordmark is live: its vivid clock runs while the screen
/// shows (frames wanted), and holds under reduced motion.
#[test]
fn the_headers_wordmark_is_live() {
    fn check(name: &str, env: &Env, screen: impl ddi_ui::Screen + 'static) {
        let mut h = harness([1280.0, 720.0], DESIGN);
        h.push(screen);
        h.run(1.0);
        let time = |h: &Harness| match &h.ui.actor("TitleLayer0").unwrap().kind {
            Kind::Sprite(s) => s.shape.vivid.unwrap().time,
            _ => panic!("{name}: no sprite"),
        };
        let t = time(&h);
        assert!(t > 0.5, "{name}: {t}");
        assert!(h.ui.needs_redraw(), "{name}: frames wanted");
        env.reduced_motion.set(true);
        h.run(0.5);
        let held = time(&h);
        h.run(0.5);
        assert_eq!(time(&h), held, "{name}: still under reduced motion");
        assert!(!h.ui.needs_redraw(), "{name}: at rest");
        env.reduced_motion.set(false);
    }
    let theme = Rc::new(Infinito::new());
    let env = env(&theme);
    check("options", &env, sample::options_screen(&env, None));
    check("options-section", &env, sample::options_section_screen(&env, None));
    check(
        "credits",
        &env,
        sample::credits_page(&env, &screens::credits::sample()),
    );
    check("select", &env, sample::select_screen(&env, None));
    check("start", &env, sample::start_screen(&env, false));
}

fn active_count(h: &Harness) -> usize {
    h.drawn
        .iter()
        .filter(|d| {
            matches!(d, ddi_actor::Drawn::Quad(q)
        if q.shape.vivid.is_some_and(|v| v.screen_space && v.evolution_speed == 8.0))
        })
        .count()
}

#[test]
fn title_focus_has_a_centered_three_pixel_gap_and_only_one_live_outline() {
    let theme = Rc::new(Infinito::new());
    let env = env(&theme);
    let mut h = harness([1280.0, 720.0], DESIGN);
    h.push(sample::start_screen(&env, false));
    h.run(1.0);
    assert_eq!(active_count(&h), 0);
    h.key("a", "a");
    h.frame(1.0 / 60.0);
    let primary = h.ui.actor("Singleplayer").unwrap();
    let part =
        |name| ddi_ui::hit::actor_at(primary, &ddi_ui::hit::find(primary, name).unwrap()).unwrap();
    let plate = part("Plate");
    let outline = h.ui.actor("ActiveOutline").unwrap();
    assert_ne!(plate.current().diffuse[0], theme.c("Accent"));
    let Kind::Sprite(ring) = &outline.kind else {
        panic!()
    };
    assert_eq!(ring.shape.outline, 3.0);
    let bounds = |name| {
        ddi_ui::hit::bounds(
            primary,
            &ddi_actor::TRANSFORM_IDENTITY,
            &ddi_ui::hit::find(primary, name).unwrap(),
        )
        .unwrap()
    };
    let [px0, py0, px1, py1] = bounds("Plate");
    let [rx0, ry0, rx1, ry1] = h.ui.bounds("ActiveOutline").unwrap();
    for gap in [px0 - rx0, py0 - ry0, rx1 - px1, ry1 - py1] {
        assert!(
            (gap - 6.0).abs() < 0.001,
            "3 px line + 3 px clear gap on every side: {gap}"
        );
    }
    assert_eq!(active_count(&h), 1);
    h.key("ArrowDown", "ArrowDown");
    h.key("ArrowDown", "ArrowDown");
    for _ in 0..20 {
        h.frame(1.0 / 60.0);
        assert!(active_count(&h) <= 1);
    }
    assert_eq!(h.ui.focused(), Some("Options"));
    assert_eq!(active_count(&h), 1);
    let paint = |h: &Harness| {
        let control = h.ui.actor("Options").unwrap();
        let a = ddi_ui::hit::actor_at(
            control,
            &ddi_ui::hit::find(control, "ActiveOutline").unwrap(),
        )
        .unwrap();
        let Kind::Sprite(s) = &a.kind else { panic!() };
        s.shape.vivid.unwrap()
    };
    env.reduced_motion.set(true);
    h.run(0.5);
    let frozen = paint(&h);
    h.run(0.5);
    assert_eq!(paint(&h), frozen);
    assert!(!h.ui.needs_redraw());
}

#[test]
fn the_song_is_the_only_active_element_even_when_a_chart_is_selected() {
    let theme = Rc::new(Infinito::new());
    let env = env(&theme);
    for size in [[1280.0, 720.0], [390.0, 844.0]] {
        let mut h = harness(size, DESIGN);
        h.push(sample::select_screen(&env, None));
        h.run(0.5);
        assert_eq!(active_count(&h), 1);
        let wheel = h.ui.actor("Wheel").unwrap();
        assert!(ddi_ui::hit::find(wheel, "ActiveOutline").is_some());
        let slots = h.ui.actor("Wheel.Items").unwrap();
        assert!(
            slots
                .children()
                .iter()
                .all(|a| a.name.starts_with("Wheel#")),
            "decorations must not displace the list's indexed row slots"
        );
        h.key("ArrowDown", "ArrowDown");
        for _ in 0..30 {
            h.frame(1.0 / 60.0);
            assert!(active_count(&h) <= 1);
        }
        assert_eq!(active_count(&h), 1);
        if let Some(ladder) = h.ui.actor("Ladder") {
            assert!(ddi_ui::hit::find(ladder, "ActiveOutline").is_none());
        }
    }
}

/// The selected row is drawn after every other row, so its outline lies
/// over the row under it and not behind it; the slots keep their order.
#[test]
fn the_selected_rows_outline_is_drawn_over_the_next_row() {
    let theme = Rc::new(Infinito::new());
    let env = env(&theme);
    for size in [[1280.0, 720.0], [390.0, 844.0]] {
        let mut h = harness(size, DESIGN);
        h.push(sample::select_screen(&env, None));
        h.run(0.5);
        for step in 0..3 {
            let slots = h.ui.actor("Wheel.Items").unwrap();
            assert!(slots.draw_by_z, "the rows are drawn by their depth");
            let z = |a: &ddi_actor::Actor| a.current().pos[2];
            let outlined: Vec<&ddi_actor::Actor> = slots
                .children()
                .iter()
                .filter(|a| {
                    ddi_ui::hit::find(a, "ActiveOutline")
                        .and_then(|path| ddi_ui::hit::actor_at(a, &path))
                        .is_some_and(|outline| outline.visible)
                })
                .collect();
            assert_eq!(outlined.len(), 1, "one row has the outline (step {step})");
            for other in slots.children() {
                if !std::ptr::eq(other, outlined[0]) {
                    assert!(
                        z(other) < z(outlined[0]),
                        "{} would be drawn over the selected row's outline",
                        other.name
                    );
                }
            }
            h.key("ArrowDown", "ArrowDown");
            h.run(0.5);
        }
    }
}

/// How far the live outline drawn last reaches past the clip it is drawn
/// in: left, top, right, bottom (nothing: it is whole, or in no clip).
fn outline_cut(h: &Harness) -> Option<[f32; 4]> {
    use ddi_actor::Drawn;
    let mut clips = Vec::new();
    let mut cut = None;
    for d in &h.drawn {
        match d {
            Drawn::ClipPush(c) => clips.push(c.scissor),
            Drawn::ClipPop => {
                clips.pop();
            }
            Drawn::Quad(q) if q.shape.vivid.is_some_and(|v| v.evolution_speed == 8.0) => {
                let Some(clip) = clips.last() else { continue };
                let m = q.transform;
                let (w, h) = ((m[0] / 2.0).abs(), (m[3] / 2.0).abs());
                let past = [
                    clip[0] - (m[4] - w),
                    clip[1] - (m[5] - h),
                    m[4] + w - clip[2],
                    m[5] + h - clip[3],
                ];
                if past.iter().any(|p| *p > 0.1) {
                    cut = Some(past.map(|p| p.max(0.0)));
                }
            }
            _ => {}
        }
    }
    cut
}

/// Round SM: the outline of what has the focus is whole in every list
/// that cuts its rows: at the list's first row (an upright phone's song
/// select took its top edge off), at its last, and at each on the way
/// down and up again, where the row stands at the list's edge.
#[test]
fn the_outline_is_whole_at_a_clipped_lists_edges() {
    use ddi_ui::state::room::RoomClient;
    type Open<'a> = (&'a str, &'a dyn Fn(&mut Harness, &Env));
    let theme = Rc::new(Infinito::new());
    let env = env(&theme);
    // Twelve songs, so that the last row is in reach: in no pack, a song
    // the first row; or each in its own, the rows the packs' headers.
    let songs = |packs: bool| {
        let mut d = sample::select();
        d.songs.truncate(12);
        for (i, song) in d.songs.iter_mut().enumerate() {
            song.pack = packs.then(|| format!("Pack {i:02}"));
        }
        d
    };
    let select = |h: &mut Harness, e: &Env, packs: bool| {
        h.push(ddi_ui::screens::select::SelectScreen::new(
            e.clone(),
            songs(packs),
            None,
            Rc::new(|_, _, _: &Env, _| {}),
            Rc::new(|_, _| {}),
        ));
    };
    let opens: [Open; 10] = [
        ("songs", &|h, e| select(h, e, false)),
        ("packs", &|h, e| select(h, e, true)),
        ("songs in packs", &|h, e| {
            h.push(sample::select_screen(e, None))
        }),
        ("a room's songs", &|h, e| {
            h.push(sample::room_select(
                e,
                RoomClient::shared(0, 1),
                songs(false),
            ))
        }),
        ("Settings", &|h, e| h.push(sample::options_screen(e, None))),
        ("a section", &|h, e| {
            h.push(sample::options_section_screen(e, None))
        }),
        ("a page", &|h, e| {
            h.push(sample::credits_page(e, &screens::credits::sample()))
        }),
        ("the join page", &|h, e| {
            h.push(screens::online::OnlineScreen::new(
                e.clone(),
                sample::online(ddi_ui::state::online::Platform::Web),
                screens::online::OnlinePage::JoinLink,
                Rc::new(|_, _| {}),
            ))
        }),
        ("a stage's results", &|h, e| h.push(stage_results(e))),
        ("the import's report", &|h, e| {
            h.push(long_import_report(e, 60))
        }),
    ];
    let mut cuts = Vec::new();
    for (size, design) in [
        ([390.0, 844.0], COMPACT),
        ([844.0, 390.0], COMPACT),
        ([1280.0, 720.0], DESIGN),
    ] {
        for (name, open) in opens {
            let mut h = harness(size, design);
            open(&mut h, &env);
            h.run(0.5);
            let mut drawn = active_count(&h);
            // Along the tabs too, where the first row is one of tabs.
            let tabs = h.ui.actor("Tab.Stage").map_or(0, |_| 3);
            let walk = [("ArrowDown", 14), ("ArrowUp", 16), ("ArrowRight", tabs)];
            let keys = walk.iter().flat_map(|&(k, n)| std::iter::repeat_n(k, n));
            for (step, key) in keys.enumerate() {
                h.key(key, key);
                h.run(0.5);
                drawn += active_count(&h);
                if let Some(past) = outline_cut(&h) {
                    cuts.push(format!("{name} at {size:?}, step {step}: {past:?}"));
                }
            }
            assert!(drawn > 12, "{name} at {size:?}: {drawn} outlines");
        }
    }
    assert!(cuts.is_empty(), "{cuts:#?}");
}

/// A practice stage's results, on their tabs, before the others' are in.
fn stage_results(env: &Env) -> screens::results::ResultsScreen {
    use ddi_ui::screens::data::ResultsKind;
    let room = ddi_ui::state::room::RoomClient::shared(0, 1);
    let mut song = sample::select().songs.remove(0);
    song.charts[0].digest = Some(ddi_chart::ChartDigest(1));
    let stage = {
        let mut r = room.borrow_mut();
        r.set_rules_seen(true);
        r.pick(&song, &song.charts[0]).unwrap();
        for job in r.take_load_jobs() {
            r.finish_load(&job, Ok(()));
        }
        r.set_ready(true).unwrap();
        let now = r.now_ms() + 3_000;
        r.tick(now);
        r.take_stage_order().expect("the stage's order").stage
    };
    let mut data = sample::results();
    data.kind = ResultsKind::Stage;
    screens::results::ResultsScreen::new(env.clone(), data, Default::default())
        .with_room(room, stage)
}

/// The report of an import of `songs` songs, each on a line of its list.
fn long_import_report(env: &Env, songs: usize) -> screens::select_dialogs::ImportDialog {
    use ddi_ui::screens::data::{ImportReportView, ImportView};
    let view = ImportView {
        report: Some(ImportReportView::Worded {
            summary: format!("Imported {songs} songs."),
            error: false,
            sections: vec![(
                "Songs".into(),
                (0..songs).map(|i| format!("Song {i}")).collect(),
            )],
        }),
        ..ImportView::default()
    };
    let view = Rc::new(std::cell::RefCell::new(view));
    screens::select_dialogs::ImportDialog::new(env.clone(), view, None)
}

/// Round SM3: the outline is whole around every tile of every chooser
/// Settings opens, over a phone held upright and sideways and a wide
/// window (sideways, a tile with a note of two lines lost its bottom).
#[test]
fn the_outline_is_whole_around_every_choosers_tiles() {
    use ddi_ui::state::settings::{Level, Settings};
    use screens::chooser::{Area, ChooserDialog, Host};
    use screens::options_choosers::{Entry, entry};
    use screens::options_model::{OptionsModel, World};
    let theme = Rc::new(Infinito::new());
    let env = env(&theme);
    let model = OptionsModel::new(Settings::default(), World::default());
    let ids: Vec<String> = (model.data_at(Level::Advanced).sections.iter())
        .flat_map(|s| s.options.iter().map(|o| o.id.clone()))
        .collect();
    let mut cuts = Vec::new();
    // Where Settings puts them (`OptionsScreen::chooser_area_on`), on its
    // own size and zoom: a phone held upright is laid out 480 wide.
    for (size, design, screen, zoom, panel) in [
        (
            [390.0, 844.0],
            COMPACT,
            [480.0, 1038.0],
            844.0 / 480.0,
            [12.0, 50.0, 456.0, 976.0],
        ),
        (
            [844.0, 390.0],
            COMPACT,
            [844.0, 390.0],
            1.0,
            [12.0, 50.0, 820.0, 328.0],
        ),
        (
            [1280.0, 720.0],
            DESIGN,
            [1280.0, 720.0],
            1.0,
            [32.0, 88.0, 1216.0, 584.0],
        ),
    ] {
        let mut choosers = 0;
        for id in &ids {
            let Some(Entry::Tiles(spec)) = entry(&model, id) else {
                continue;
            };
            let host = Host {
                pick: Rc::new(|_, _, _| {}),
                respec: Rc::new(|| None),
                sound: None,
                clock: None,
            };
            let area = Area {
                screen,
                zoom,
                panel,
                upright: size[0] < size[1],
            };
            let mut h = harness(size, design);
            let tiles = spec.tiles.len();
            h.push(ChooserDialog::new(env.clone(), spec, area, host));
            // It opens on the chosen tile: from the first one, every tile.
            for _ in 1..tiles {
                h.key("ArrowLeft", "ArrowLeft");
            }
            for i in 0..tiles {
                h.run(0.2);
                let tile = format!("Tile{i}");
                assert_eq!(h.ui.focused(), Some(tile.as_str()), "{id} at {size:?}");
                assert_eq!(active_count(&h), 1, "{id}, {tile} at {size:?}");
                if let Some(past) = outline_cut(&h) {
                    cuts.push(format!("{id} at {size:?}, {tile}: {past:?}"));
                }
                h.key("ArrowRight", "ArrowRight");
            }
            choosers += 1;
        }
        assert!(choosers > 20, "{size:?}: {choosers} choosers");
    }
    assert!(cuts.is_empty(), "{cuts:#?}");
}

/// A list draws past its rectangle for the outline alone: on the side
/// where the row with the focus stands, while it does, and never for
/// pointers.
#[test]
fn a_list_reaches_past_its_edge_only_where_the_outline_stands() {
    use ddi_ui::PointerPhase;
    let theme = Rc::new(Infinito::new());
    let env = env(&theme);
    for size in [[390.0, 844.0], [844.0, 390.0]] {
        let mut h = harness(size, COMPACT);
        let mut data = sample::select();
        data.songs.truncate(16);
        for (i, song) in data.songs.iter_mut().enumerate() {
            song.pack = Some(format!("Pack {i:02}"));
        }
        h.push(ddi_ui::screens::select::SelectScreen::new(
            env.clone(),
            data,
            None,
            Rc::new(|_, _, _: &Env, _| {}),
            Rc::new(|_, _| {}),
        ));
        h.run(0.5);
        let room = |h: &Harness| h.ui.actor("Wheel").unwrap().clip_room;
        let walk = |h: &mut Harness, key: &str| {
            for _ in 0..20 {
                h.key(key, key);
                h.run(0.5);
            }
        };
        // The last pack opened: its song is the list's last row.
        walk(&mut h, "ArrowDown");
        h.key("Enter", "Enter");
        h.run(0.5);
        walk(&mut h, "ArrowDown");
        let [_, above, _, under] = room(&h);
        assert!(above == 0.0 && under > 0.0, "{size:?}: {above}, {under}");
        assert_eq!(outline_cut(&h), None);
        walk(&mut h, "ArrowUp");
        let [_, above, _, under] = room(&h);
        assert!(above > 0.0 && under == 0.0, "{size:?}: {above}, {under}");
        // Drawn in, and no more: a pointer there is not over the list.
        let [x0, top, x1, _] = h.ui.bounds("Wheel").unwrap();
        let middle = (x0 + x1) / 2.0;
        h.hover([middle, top - 2.0]);
        let over = h.ui.hovered();
        assert!(!over.iter().any(|n| n == "Wheel"), "{over:?}");
        // The row with the focus goes half out, cut as any other.
        for (phase, up) in [
            (PointerPhase::Down, 0.0),
            (PointerPhase::Move, 15.0),
            (PointerPhase::Move, 30.0),
        ] {
            h.pointer(1, PointerKind::Touch, phase, [middle, top + 120.0 - up]);
        }
        h.frame(0.1);
        assert!(active_count(&h) > 0);
        assert_eq!(room(&h)[1], 0.0, "{size:?}");
    }
}

/// The import's report has the focus itself: its outline is whole and its
/// rows are still cut at its rectangle.
#[test]
fn the_import_reports_outline_is_drawn_beside_its_rows() {
    let theme = Rc::new(Infinito::new());
    let env = env(&theme);
    let mut h = harness([390.0, 844.0], COMPACT);
    h.push(long_import_report(&env, 60));
    h.run(0.5);
    for _ in 0..6 {
        if h.ui.focused() != Some("Report") {
            h.key("ArrowDown", "ArrowDown");
        }
        h.run(0.5);
    }
    assert_eq!(h.ui.focused(), Some("Report"));
    assert_eq!((active_count(&h), outline_cut(&h)), (1, None));
    assert_eq!(h.ui.actor("Report").unwrap().clip_room, [0.0; 4]);
}

/// Round SF (checking the commit before): the selected row drawn over
/// the others takes no tap meant for the row under it. A click or a tap
/// on that row, at its middle or just under the selected row, selects
/// it.
#[test]
fn a_tap_on_the_row_under_the_selected_one_selects_it() {
    let theme = Rc::new(Infinito::new());
    let env = env(&theme);
    let state = env.state.clone();
    for (size, design) in [([1280.0, 720.0], DESIGN), ([390.0, 844.0], COMPACT)] {
        for near_top in [false, true] {
            let mut h = harness(size, design);
            let mut d = sample::select();
            for song in &mut d.songs {
                song.pack = None;
            }
            h.push(ddi_ui::screens::select::SelectScreen::new(
                env.clone(),
                d,
                None,
                Rc::new(|_, _, _: &Env, _| {}),
                Rc::new(|_, _| {}),
            ));
            h.run(0.6);
            let selected = state.borrow().selected_row.clone().expect("a row");
            let plate = |h: &Harness, name: &str| h.ui.bounds_of(name, "Plate");
            let sel = plate(&h, &selected).expect("its plate");
            // The row drawn right under it.
            let slots = h.ui.actor("Wheel.Items").unwrap();
            let next = slots
                .children()
                .iter()
                .filter(|a| a.visible && a.name != selected)
                .filter_map(|a| Some((a.name.clone(), plate(&h, &a.name)?)))
                .filter(|(_, b)| b[1] >= sel[3] - 1.0)
                .min_by(|a, b| a.1[1].total_cmp(&b.1[1]))
                .expect("a row under it");
            let b = next.1;
            let y = if near_top { b[1] + 3.0 } else { (b[1] + b[3]) / 2.0 };
            h.tap_at(ddi_ui::PointerKind::Mouse, [(b[0] + b[2]) / 2.0, y]);
            h.run(0.6);
            let now = state.borrow().selected_row.clone();
            assert_ne!(now.as_deref(), Some(selected.as_str()), "{size:?} top {near_top}: {next:?}");
            assert_eq!(now.as_deref(), Some(next.0.as_str()), "{size:?} top {near_top}");
        }
    }
}

#[test]
fn options_pages_and_dialogs_share_one_active_decoration() {
    use ddi_ui::screens::dialog::ConfirmDialog;
    let theme = Rc::new(Infinito::new());
    let env = env(&theme);
    let mut h = harness([1280.0, 720.0], DESIGN);
    h.push(sample::options_screen(&env, None));
    h.run(0.5);
    assert_eq!(active_count(&h), 1);
    h.key("ArrowDown", "ArrowDown");
    h.run(0.2);
    assert_eq!(active_count(&h), 1);
    h.ui.push(ConfirmDialog::new(
        env.clone(),
        "Example",
        "Confirm?",
        "Apply",
        Rc::new(|_| {}),
    ));
    for _ in 0..30 {
        h.frame(1.0 / 60.0);
        assert!(active_count(&h) <= 1);
    }
    assert_eq!(
        active_count(&h),
        1,
        "only the dialog, never its covered screen"
    );
    h.ui.push(sample::credits_page(&env, &screens::credits::sample()));
    h.run(0.5);
    h.key("ArrowDown", "ArrowDown");
    h.run(0.2);
    assert_eq!(
        active_count(&h),
        1,
        "the page's selected item uses the same visual"
    );
}

/// Rain uses the screen clock, pauses for reduced motion, and survives relayout.
#[test]
fn title_background_freezes_without_losing_its_place() {
    let theme = Rc::new(Infinito::new());
    let env = env(&theme);
    let mut h = harness([1280.0, 720.0], DESIGN);
    h.push(sample::start_screen(&env, false));
    let positions = |h: &Harness| {
        h.ui.actor("MenuBackground")
            .unwrap()
            .children()
            .iter()
            .map(|a| a.current().pos)
            .collect::<Vec<_>>()
    };
    let initial = positions(&h);
    h.run(1.0);
    assert_ne!(initial, positions(&h));
    env.reduced_motion.set(true);
    h.run(1.0);
    let still = positions(&h);
    h.run(1.0);
    assert_eq!(still, positions(&h));
    assert!(!h.ui.needs_redraw());
    // A relayout at the same dimensions must keep the animation clock.
    h.ui.handle(ddi_ui::UiEvent::Resize {
        size: [640.0, 360.0],
        ratio: 1.0,
    });
    h.ui.handle(ddi_ui::UiEvent::Resize {
        size: [1280.0, 720.0],
        ratio: 1.0,
    });
    h.run(0.1);
    assert_eq!(still, positions(&h));
    env.reduced_motion.set(false);
    h.run(0.5);
    assert_ne!(still, positions(&h));
    assert!(h.ui.needs_redraw());
}

/// The menus' parts come in from their edges and leave to them, screens
/// following each other (plan `theme`, "Transitions"): song
/// select's header from above, its footer from below, the wheel from the
/// right and the song's side from the left; the start menu leaves before
/// song select comes in, and comes in again after it; reduced motion
/// moves nothing.
#[test]
fn the_menus_move_part_by_part_and_follow_each_other() {
    let theme = Rc::new(Infinito::new());
    let env = env(&theme);
    let rects = |h: &Harness| {
        ["Header", "Footer", "Wheel", "Song"].map(|n| h.ui.bounds(n).unwrap_or([0.0; 4]))
    };
    let mut h = harness([1280.0, 720.0], DESIGN);
    h.push(sample::select_screen(&env, None));
    h.frame(1.0 / 60.0);
    h.frame(1.0 / 60.0);
    let [header, footer, wheel, song] = rects(&h);
    h.run(1.0);
    let [header_at, footer_at, wheel_at, song_at] = rects(&h);
    assert!(
        header[1] < header_at[1],
        "the header from above: {header:?} to {header_at:?}"
    );
    assert!(
        footer[1] > footer_at[1],
        "the footer from below: {footer:?} to {footer_at:?}"
    );
    assert!(
        wheel[0] > wheel_at[0],
        "the wheel from the right: {wheel:?} to {wheel_at:?}"
    );
    assert!(
        song[0] < song_at[0],
        "the song's side from the left: {song:?} to {song_at:?}"
    );
    assert_eq!(h.ui.layers()[0].phase, "active");

    // Reduced motion: in place from the first frame.
    env.reduced_motion.set(true);
    let mut h = harness([1280.0, 720.0], DESIGN);
    h.push(sample::select_screen(&env, None));
    h.frame(1.0 / 60.0);
    let early = rects(&h);
    h.run(1.0);
    assert_eq!(early, rects(&h), "reduced motion: nothing moves");
    env.reduced_motion.set(false);

    // The start menu leaves (its title up, its choices down) before song
    // select comes in, and comes in again once song select has left.
    let mut h = harness([1280.0, 720.0], DESIGN);
    h.push(sample::start_screen(&env, false));
    h.run(0.5);
    h.key("a", "a");
    h.frame(1.0 / 60.0);
    let title = h.ui.bounds("Title").unwrap();
    let choice = h.ui.bounds("Singleplayer").unwrap();
    h.key("Enter", "Enter");
    h.run(0.05);
    let phases = |h: &Harness| -> Vec<(String, &'static str)> {
        h.ui.layers()
            .into_iter()
            .map(|l| (l.name, l.phase))
            .collect()
    };
    assert_eq!(phases(&h), vec![("start".to_string(), "covering")]);
    assert!(
        h.ui.bounds("Title").unwrap()[1] < title[1],
        "the title leaves up"
    );
    assert!(
        h.ui.bounds("Singleplayer").unwrap()[1] > choice[1],
        "the choices leave down"
    );
    h.run(0.6);
    assert_eq!(
        phases(&h),
        vec![
            ("start".to_string(), "covered"),
            ("select".to_string(), "active")
        ]
    );
    assert_eq!(
        h.ui.bounds("Singleplayer").unwrap(),
        choice,
        "back in place, unseen"
    );
    h.key("Escape", "Escape");
    h.run(0.05);
    assert_eq!(
        phases(&h),
        vec![
            ("start".to_string(), "covered"),
            ("select".to_string(), "out")
        ]
    );
    h.run(0.15);
    assert_eq!(phases(&h), vec![("start".to_string(), "in")]);
    assert!(
        h.ui.bounds("Title").unwrap()[1] < title[1],
        "the title comes down again"
    );
    h.run(0.5);
    assert_eq!(phases(&h), vec![("start".to_string(), "active")]);
    assert_eq!(h.ui.bounds("Title").unwrap(), title);
    assert_eq!(h.ui.focused(), Some("Singleplayer"));
}

/// A page's zone is a card: an item in it lights the whole card, an
/// item outside one lights itself.
#[test]
fn an_item_in_a_zone_lights_its_card() {
    use ddi_ui::screens::page::{Action, Block, PageDoc, PageScreen, PageShell, PageTitle};
    let theme = Rc::new(Infinito::new());
    let env = env(&theme);
    let doc = PageDoc {
        title: PageTitle::new("Studio", "STUDIO"),
        blocks: vec![
            Block::Actions(vec![Action::new("a", "Outside")]),
            Block::Zone {
                id: "card".into(),
                body: vec![
                    Block::Subheading("A line".into()),
                    Block::Action {
                        id: "b".into(),
                        label: "An example".into(),
                    },
                    Block::Actions(vec![Action::new("c", "Inside")]),
                ],
            },
        ],
    };
    let shell: PageShell = Rc::new(|_, _| None);
    let mut h = harness([1280.0, 720.0], DESIGN);
    h.push(PageScreen::new(env.clone(), "studio", doc).with_shell(shell, Rc::default()));
    h.run(0.5);
    let ring = |h: &mut Harness| {
        h.run(0.05);
        assert_eq!(active_count(h), 1);
        h.ui.bounds("ActiveOutline").unwrap()
    };
    h.key("ArrowDown", "ArrowDown");
    let item = h.ui.bounds("Item0").unwrap();
    let r = ring(&mut h);
    for gap in [
        item[0] - r[0],
        item[1] - r[1],
        r[2] - item[2],
        r[3] - item[3],
    ] {
        assert!((gap - 6.0).abs() < 0.01, "around the button: {gap}");
    }
    let [zx0, zy0, zx1, zy1] = h.ui.bounds("Zone.card").unwrap();
    for item in 1..=2 {
        h.key("ArrowDown", "ArrowDown");
        let r = ring(&mut h);
        for gap in [zx0 - r[0], zy0 - r[1], r[2] - zx1, r[3] - zy1] {
            assert!(
                (gap - 6.0).abs() < 0.01,
                "item {item}: around the card, {gap}"
            );
        }
    }
}

/// The credits arrive after their page came in (the web reads them
/// later): the column keeps its motion, the title changes in place.
#[test]
fn a_page_filled_later_keeps_its_entrance() {
    use ddi_ui::screens::page::{PAGE_CHANGED, PageFeed, PageScreen, PageShell};
    let theme = Rc::new(Infinito::new());
    let env = env(&theme);
    let feed: PageFeed = Rc::default();
    let shell: PageShell = Rc::new(|_, _| None);
    let mut h = harness([1280.0, 720.0], DESIGN);
    h.push(
        PageScreen::new(env.clone(), "credits", screens::credits::waiting(None))
            .with_shell(shell, feed.clone()),
    );
    h.frame(1.0 / 60.0);
    let early = h.ui.bounds("Column").unwrap();
    *feed.borrow_mut() = Some(screens::credits::doc(
        &screens::credits::sample(),
        Default::default(),
    ));
    h.ui.broadcast(ddi_ui::Message::new(PAGE_CHANGED));
    h.run(0.1);
    let filled = h.ui.bounds("Column").unwrap();
    h.run(1.0);
    let rest = h.ui.bounds("Column").unwrap();
    assert!(
        early[0] > rest[0],
        "coming in from the right: {early:?} to {rest:?}"
    );
    assert!(
        filled[0] > rest[0] && filled[0] < early[0],
        "still coming in once filled: {filled:?}"
    );
    assert!(h.texts().iter().any(|t| t == "CREDITS"), "{:?}", h.texts());
}

/// The app's notices (the chrome) take their room at the top right after
/// a screen was built: the screen lays itself out below them without
/// losing its entrance.
#[test]
fn the_chrome_arriving_keeps_a_screens_entrance() {
    struct Strip;
    impl ddi_ui::Screen for Strip {
        fn name(&self) -> &str {
            "strip"
        }
        fn build(&mut self, _cx: &mut ddi_ui::Cx) -> ddi_actor::Actor {
            ddi_actor::Actor::new(ddi_actor::Kind::Frame(vec![]))
        }
        fn reserve(&self) -> f32 {
            69.0
        }
    }
    fn check(name: &str, part: &str, from_right: bool, screen: impl ddi_ui::Screen + 'static) {
        let mut h = harness([1280.0, 720.0], DESIGN);
        h.push(screen);
        h.ui.push_chrome(Strip);
        h.run(0.1);
        let early = h.ui.bounds(part).unwrap();
        h.run(1.0);
        let rest = h.ui.bounds(part).unwrap();
        assert!(
            if from_right {
                early[0] > rest[0]
            } else {
                early[0] < rest[0]
            },
            "{name}: {part} still coming in from its side after the chrome came: {early:?} to {rest:?}"
        );
    }
    let theme = Rc::new(Infinito::new());
    let env = env(&theme);
    check(
        "credits",
        "Column",
        true,
        sample::credits_page(&env, &screens::credits::sample()),
    );
    check(
        "options",
        "RowsClip",
        true,
        sample::options_section_screen(&env, None),
    );
    check("select", "Song", false, sample::select_screen(&env, None));
}

#[test]
fn specific_keys_and_custom_printing_keep_distinct_semantics() {
    use ddi_ui::keycaps::{KeyShape, KeyboardKey as K, Keycap};
    let theme = Infinito::new();
    let mut hint = theme
        .component(
            "KeyHint",
            &Spec::new([0.0, 32.0], "Play").with_keycaps([
                K::Enter.into(),
                Keycap::custom("Enter", KeyShape::Normal),
                Keycap::custom("SPACE", KeyShape::Normal),
                Keycap::custom("Jump", KeyShape::Space),
                K::Character('e').into(),
                Keycap::custom("e", KeyShape::Normal),
            ]),
        )
        .unwrap();
    for (i, expected) in ["enter", "Enter", "SPACE", "Jump", "E", "e"]
        .iter()
        .enumerate()
    {
        let part = ddi_ui::widgets::part(&mut hint, &format!("Key{i}")).unwrap();
        let Kind::Text(t) = &part.kind else {
            panic!("text legend");
        };
        assert_eq!(t.text(), *expected);
        assert!(t.style().italic);
        assert_eq!(t.style().weight, 400);
        assert_eq!(t.style().size(), 10.0);
    }
    // Spelling alone never supplies a special shape or the Enter mark.
    assert!(ddi_ui::widgets::part(&mut hint, "Mark0").is_some());
    assert!(ddi_ui::widgets::part(&mut hint, "Mark1").is_none());
    for (i, space) in [(2, false), (3, true)] {
        let part = ddi_ui::widgets::part(&mut hint, &format!("Cap{i}")).unwrap();
        let Kind::Sprite(cap) = &part.kind else {
            panic!("cap body");
        };
        assert_eq!(cap.states[0].rect[1] == 0.8, space);
    }
}

/// What the announcer studio's scenes point at on song select is the
/// part itself, in this look: the chart's level, its best (or where it
/// would be), the screen's name.
#[test]
fn song_selects_spots_are_its_parts() {
    let theme = Rc::new(Infinito::new());
    let env = env(&theme);
    let mut h = harness([1280.0, 720.0], DESIGN);
    h.push(sample::select_screen(&env, None));
    h.run(0.5);
    let mut ring = |what: ddi_ui::Mark| {
        h.ui.mark(Some(what));
        h.ui.mark_bounds()
            .unwrap_or_else(|| panic!("nothing at {}", what.as_str()))
    };
    let row = ring(ddi_ui::Mark::Chart);
    let inside = |r: [f32; 4]| r[0] >= row[0] && r[2] <= row[2] && r[1] >= row[1] && r[3] <= row[3];
    let level = ring(ddi_ui::Mark::ChartLevel);
    assert!(
        inside(level) && level[2] - level[0] < 60.0,
        "{level:?} in {row:?}"
    );
    let best = ring(ddi_ui::Mark::ChartBest);
    assert!(
        inside(best) && best[2] - best[0] < 160.0,
        "{best:?} in {row:?}"
    );
    // (A chart button holds its level and its lamp: the best is the
    // button.)
    let screen = ring(ddi_ui::Mark::Screen);
    assert!(screen[3] <= 64.0, "{screen:?}");
}

/// What an actor and everything under it show (the active outline, a
/// decoration left where it was, aside).
fn summary(a: &Actor, out: &mut Vec<String>) {
    if a.name == "ActiveOutline" {
        return;
    }
    let s = a.current();
    let text = match &a.kind {
        Kind::Text(t) => t.text().to_string(),
        _ => String::new(),
    };
    out.push(format!(
        "{} {text:?} {} {:?} {:?} {:?}",
        a.name, a.visible, s.pos, s.scale, s.diffuse
    ));
    for c in a.children() {
        summary(c, out);
    }
}

/// A song reached by moving down the wheel shows the ladder and the tabs
/// a screen opened on that song shows (their rows are refilled, not made
/// again, and the tabs kept while their counts and selection hold).
#[test]
fn refilled_chart_buttons_and_kept_tabs_match_ones_made_afresh() {
    fn state(h: &Harness) -> Vec<String> {
        let mut out = Vec::new();
        summary(h.actor("Charts"), &mut out);
        summary(h.actor("Tabs"), &mut out);
        out
    }
    let theme = Rc::new(Infinito::new());
    let env = env(&theme);
    let songs = sample::select().songs;
    let open = |id: &str| {
        let play: screens::select::PlayFn = Rc::new(|_, _, _: &Env, _: &mut ddi_ui::Cx| {});
        let options: screens::select::OpenFn = Rc::new(|_: &Env, _: &mut ddi_ui::Cx| {});
        screens::select::SelectScreen::new(env.clone(), sample::select(), Some(id), play, options)
    };
    let mut browsed = harness([1280.0, 720.0], DESIGN);
    browsed.push(sample::select_screen(&env, None));
    browsed.run(0.5);
    let mut seen = 0;
    for step in 0..songs.len().min(12) {
        for _ in 0..30 {
            browsed.frame(1.0 / 60.0);
        }
        let id = env.state.borrow().song_id.clone();
        let mut fresh = harness([1280.0, 720.0], DESIGN);
        fresh.push(open(&id));
        fresh.run(0.5);
        assert_eq!(state(&browsed), state(&fresh), "step {step}, song {id}");
        seen += 1;
        browsed.key("ArrowDown", "ArrowDown");
    }
    assert!(seen > 3);
}

/// Moving the focus along the rows leaves them, the lit buttons of a row
/// of actions and the description as a screen built with that focus has
/// them.
#[test]
fn a_focus_moved_along_the_rows_matches_a_screen_built_with_it() {
    fn state(h: &Harness) -> Vec<String> {
        let mut out = Vec::new();
        summary(h.actor("RowsClip"), &mut out);
        summary(h.actor("Description"), &mut out);
        out
    }
    use screens::data::OptionKind;
    let theme = Rc::new(Infinito::new());
    let env = env(&theme);
    let data = || {
        let mut d = sample::options(0);
        let rows = &mut d.sections[0].options;
        for i in [1, 2] {
            rows[i].kind = OptionKind::Actions(vec!["One".into(), "Two".into(), "Three".into()]);
            rows[i].index = 1;
        }
        d
    };
    let mut moved = harness([1280.0, 720.0], DESIGN);
    screens::options::forget_last_section();
    moved.push(screens::options::OptionsScreen::new(env.clone(), data(), None).in_section());
    moved.run(0.5);
    let n = data().sections[0].options.len();
    // Along the cards and back part of the way.
    for key in std::iter::repeat_n("ArrowRight", n - 1).chain(std::iter::repeat_n("ArrowLeft", n / 2))
    {
        moved.key(key, key);
        moved.run(0.2);
        let (section, option, scroll) = {
            let st = env.state.borrow();
            (st.section.clone(), st.option_id.clone(), st.scroll)
        };
        let mut fresh = harness([1280.0, 720.0], DESIGN);
        fresh.push(
            screens::options::OptionsScreen::new(env.clone(), data(), None).with_position(Some((
                section,
                option.clone(),
                scroll,
            ))),
        );
        fresh.run(0.5);
        assert!(state(&moved) == state(&fresh), "{key} to {option}");
    }
}

/// Round Y3: song select's footer hints never run into each other, its
/// note or its links, with the real look, at every width the footer
/// shows at (a phone's compact layout has none) and in English, Japanese
/// and the long pseudo-language: on a bundled song, an imported one (its
/// Delete and Manage…), a pack's header, the Favorites pack's and a song
/// in it (F), with and without the plays' P and the editor's E, and on a
/// CPU practice room's picker's list (Rules, L). Where they do not fit,
/// the least important leave first (`footer_drop` in `select.rs`).
#[test]
fn song_selects_footer_hints_never_overlap() {
    use ddi_ui::screens::select::SelectScreen;
    let theme = Rc::new(Infinito::new());
    let env = env(&theme);
    let mut data = sample::select();
    // Imported songs played in the style shown: their whole hints.
    let style = data.style.clone().unwrap_or_else(|| "dance-single".into());
    for s in &mut data.songs {
        if s.pack.is_some() {
            s.removable = true;
            for c in &mut s.charts {
                c.style = style.clone();
            }
        }
    }
    for p in &mut data.packs {
        p.removable = true;
    }
    let mut seen_kinds = std::collections::BTreeSet::new();
    for lang in ["en", "ja", "qps-ploc"] {
        assert!(ddi_l10n::force(lang), "{lang}");
        for size in [[1280.0, 720.0], [1024.0, 576.0], [844.0, 390.0]] {
            let design = if size[1] < 500.0 { COMPACT } else { DESIGN };
            for (extras, room) in [(false, false), (true, false), (true, true)] {
                let mut h = harness(size, design);
                let mut screen = SelectScreen::new(
                    env.clone(),
                    data.clone(),
                    None,
                    Rc::new(|_, _, _: &Env, _| {}),
                    Rc::new(|_, _| {}),
                );
                if extras {
                    screen = screen.with_plays(Rc::new(|_, _| Vec::new())).with_editing();
                }
                if room {
                    let r = ddi_ui::state::room::RoomClient::shared(0, 1);
                    screen = screen.with_room(r, Rc::new(|_, _| {}));
                }
                h.push(screen);
                h.run(0.6);
                // The heart on the first song: the Favorites pack at the top.
                if !room {
                    h.key("KeyF", "f");
                    h.run(0.3);
                }
                for step in 0..14 {
                    let hints = env.state.borrow().hints.clone();
                    let what = format!("{lang} {size:?} extras {extras} room {room} step {step}: {hints:?}");
                    let Some(footer) = h.ui.bounds("Footer") else {
                        assert!(size[1] < 500.0, "no footer: {what}");
                        break;
                    };
                    let mut boxes: Vec<(String, [f32; 4])> = Vec::new();
                    for i in 0..24 {
                        if let Some(b) = h.ui.bounds_of("Footer", &format!("Hint{i}")) {
                            boxes.push((format!("Hint{i}"), b));
                        }
                    }
                    if let Some(b) = h.ui.bounds_of("Footer", "Footer.Note") {
                        boxes.push(("Note".into(), b));
                    }
                    for link in ["Link.Manage", "Link.Add", "Room.Rules", "Link.Options", "Link.Calibrate"] {
                        if let Some(b) = h.ui.bounds_of("Footer", link) {
                            boxes.push((link.into(), b));
                        }
                    }
                    for (n, b) in &boxes {
                        assert!(b[0] >= footer[0] - 0.5 && b[2] <= footer[2] + 0.5, "{n} off the screen {b:?}: {what}");
                    }
                    for (i, (a, ba)) in boxes.iter().enumerate() {
                        for (b, bb) in &boxes[i + 1..] {
                            let overlap = ba[2].min(bb[2]) - ba[0].max(bb[0]);
                            assert!(overlap <= 0.5, "{a} {ba:?} and {b} {bb:?} overlap: {what}");
                        }
                    }
                    let kind = if hints.iter().any(|t| t.starts_with("DEL"))
                        && hints.iter().any(|t| t.starts_with("ENTER"))
                    {
                        "imported"
                    } else if hints.iter().any(|t| t.starts_with("TAB")) {
                        "bundled"
                    } else {
                        "header"
                    };
                    seen_kinds.insert(kind);
                    if hints.iter().any(|t| t.starts_with("F ")) {
                        seen_kinds.insert("favorite");
                    }
                    if hints.iter().any(|t| t.starts_with("L ")) {
                        seen_kinds.insert("room");
                    }
                    // A pack's header: opened, its songs next.
                    if kind == "header" && step % 4 == 1 {
                        h.key("Enter", "Enter");
                        h.run(0.45);
                    }
                    h.key("ArrowDown", "ArrowDown");
                    h.run(0.45);
                }
            }
        }
    }
    ddi_l10n::force("en");
    for k in ["imported", "bundled", "header", "favorite", "room"] {
        assert!(seen_kinds.contains(k), "never saw {k}: {seen_kinds:?}");
    }
}

/// Song select draws in the theme as pinned: a hash of each draw list
/// (`ddi_ui::testing::rounded`) over the sample library at three sizes,
/// Chart ratings on the song's and on MSD, and after a chart and a song
/// changed by keys; a phone's sideways too. Recorded again with the song
/// side's square and radar (plan `song-navigation`, "The song
/// side"), round SLB; the phone's three again in round SLB2 (its
/// short side's cover square). Round DB moved the phone's third twice
/// (the song Down reaches has more than five Single charts: a place for
/// each, narrower, where five slid before). Round DC moved the wide
/// ones: the wide list's rows were built as the compact list's (their
/// banners smaller than their places), and a row's title ends nearer its
/// grade, a drifted row's as far before it as the drift brought it.
/// Round ST1 moved the wide ones: the footer's link says Settings.
/// Round SM moved the phone's: its list ends a little over the screen's
/// edge, and its clip has room for the outline where that stands at an
/// edge of it. Round SM3 moved the phone's on the song's ratings: its
/// rows stand as far apart as a phone's do from the first frame. Round
/// SM4 moved the first at 1024x768 on them: its chosen row is on the
/// focus line before a key moves the list.
#[test]
fn song_select_draws_in_the_theme_as_pinned() {
    use ddi_ui::screens::select::SelectScreen;
    use ddi_ui::state::ratings;
    use std::hash::{DefaultHasher, Hash, Hasher};
    let hash = |h: &Harness| {
        let mut s = DefaultHasher::new();
        ddi_ui::testing::rounded(&format!("{:?}", h.drawn)).hash(&mut s);
        s.finish()
    };
    assert!(ddi_l10n::force("en"));
    let theme = Rc::new(Infinito::new());
    let env = env(&theme);
    let mut data = sample::select();
    // A digest each, the first song's Single charts rated.
    for (s, song) in data.songs.iter_mut().enumerate() {
        for c in &mut song.charts {
            c.digest = Some(format!("{:032x}", (s as u128) << 16 | c.index as u128).parse().unwrap());
        }
    }
    let first = data.songs[0].clone();
    let mut got = Vec::new();
    for msd in [false, true] {
        ratings::set_mode(if msd { ddi_ui::state::ratings::Source::Msd } else { ddi_ui::state::ratings::Source::Song });
        for c in first.charts.iter().filter(|c| c.style == "dance-single").take(3) {
            let m = 10.0 + c.index as f32;
            ratings::remember(c.digest.unwrap(), [m, m, m - 2.0, m - 4.0, m - 1.0, m - 6.0, m - 5.0, m - 3.0]);
        }
        for (size, design) in [
            ([1280.0, 720.0], DESIGN),
            ([1024.0, 768.0], DESIGN),
            ([1440.0, 810.0], DESIGN),
            ([844.0, 390.0], COMPACT),
        ] {
            let mut h = harness(size, design);
            h.push(SelectScreen::new(
                env.clone(),
                data.clone(),
                Some(&first.id),
                Rc::new(|_, _, _: &Env, _| {}),
                Rc::new(|_, _| {}),
            ));
            h.run(1.0);
            got.push(hash(&h));
            h.key("ArrowUp", "ArrowUp");
            h.run(0.05);
            h.key("ArrowUp", "ArrowUp");
            h.run(1.0);
            got.push(hash(&h));
            h.key("ArrowDown", "ArrowDown");
            h.run(1.0);
            got.push(hash(&h));
        }
    }
    ratings::set_mode(ddi_ui::state::ratings::Source::Song);
    assert_eq!(got, THEME_PINNED, "{got:?}");
}

const THEME_PINNED: [u64; 24] = [
    16139039727275870085,
    9411098070714548160,
    16596184721804501198,
    4146891073026814931,
    6040810831248600379,
    14749700397981723206,
    16139039727275870085,
    9411098070714548160,
    16596184721804501198,
    11146859951645099190,
    17020932934623201893,
    10068415964180917721,
    1869122418756813782,
    15173312669263563960,
    7217655075536431864,
    18082438585675414012,
    5052330630956143583,
    1541573036829431682,
    1869122418756813782,
    15173312669263563960,
    7217655075536431864,
    9928230723622684493,
    834024545990451227,
    10464294643792476401,
];

/// Under "Chart ratings: DDI estimate" every number is the estimate to a
/// tenth (round AD): a list row's level whole at the row's right, clear
/// of the grade's column (round AE: no squeeze), and the chart buttons'
/// numbers inside their buttons, at the design's size and the smallest
/// wide window, and on a phone.
#[test]
fn the_estimates_tenths_fit_the_rows_and_the_chart_buttons() {
    use ddi_library::manifest::ChartEstimate;
    use ddi_ui::screens::data::{ChartEntry, Difficulty, SelectData, SongEntry};
    use ddi_ui::screens::select::SelectScreen;
    use ddi_ui::state::ratings;
    ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
    ratings::set_mode(ratings::Source::Estimate);
    let decimals = [18.84_f32, 10.04, 19.96, 11.11, 14.27, 17.77, 12.5];
    let difficulties = [
        Difficulty::Beginner,
        Difficulty::Easy,
        Difficulty::Medium,
        Difficulty::Hard,
        Difficulty::Challenge,
        Difficulty::Edit,
        Difficulty::Edit,
    ];
    let songs = (0..4u128)
        .map(|s| SongEntry {
            id: format!("s{s}"),
            title: format!("Song {s}"),
            artist: "Artist".into(),
            bpm_text: "150".into(),
            length: 120.0,
            charts: difficulties
                .iter()
                .enumerate()
                .map(|(k, d)| {
                    let digest = ddi_chart::ChartDigest(100 * s + k as u128);
                    ratings::remember_estimate(
                        digest,
                        ChartEstimate {
                            decimal: decimals[k],
                            level: decimals[k].round() as u8,
                            scalar: true,
                            studied: true,
                            profile: None,
                        },
                    );
                    ChartEntry {
                        style: "dance-single".into(),
                        difficulty: *d,
                        meter: 9,
                        notes: 300,
                        index: k,
                        name: if k >= 5 { format!("Edit {k}") } else { String::new() },
                        digest: Some(digest),
                        ..ChartEntry::default()
                    }
                })
                .collect(),
            ..SongEntry::default()
        })
        .collect();
    let data = SelectData {
        styles: sample::styles(),
        songs,
        style: Some("dance-single".into()),
        ..SelectData::default()
    };
    let theme = Rc::new(Infinito::new());
    // The radar's side (its chart buttons) at the design's size and the
    // smallest wide window; a phone's buttons.
    for (size, design) in [
        ([1280.0, 720.0], DESIGN),
        ([600.0, 480.0], DESIGN),
        ([844.0, 390.0], COMPACT),
    ] {
        let compact = design == COMPACT;
        let env = env(&theme);
        let mut h = harness(size, design);
        h.push(SelectScreen::new(
            env.clone(),
            data.clone(),
            Some("s1"),
            Rc::new(|_, _, _: &Env, _| {}),
            Rc::new(|_, _| {}),
        ));
        h.run(0.6);
        let texts = h.texts();
        for want in ["18.8", "10.0", "20.0", "11.1", "14.3"].iter().skip(usize::from(compact)) {
            assert!(texts.iter().any(|t| t == want), "{size:?}: no {want} in {texts:?}");
        }
        // The list's rows: the Hard chart's level (the difficulty kept),
        // whole, inside the row and right of the grade's column ("NEW"'s
        // pill: the songs are new).
        assert!(
            texts.iter().any(|t| t == "11.1"),
            "{size:?}: no row's 11.1 in {texts:?}"
        );
        assert!(
            !texts
                .iter()
                .any(|t| t.starts_with("11") && t.ends_with('…'))
        );
        let mut rows = 0;
        for i in 0..40 {
            let row = format!("Wheel#{i}");
            let (Some(plate), Some(level), Some(pill)) = (
                h.ui.bounds_of(&row, "Plate"),
                h.ui.bounds_of(&row, "Level"),
                h.ui.bounds_of(&row, "NewBack"),
            ) else {
                continue;
            };
            if level[2] - level[0] < 1.0 {
                continue;
            }
            rows += 1;
            assert!(
                level[2] <= plate[2] + 0.5,
                "{size:?} {row}: level {level:?} past {plate:?}"
            );
            assert!(
                level[0] > pill[2],
                "{size:?} {row}: level {level:?} on the pill {pill:?}"
            );
        }
        assert!(rows > 0, "{size:?}: no rows found");
        // The chart buttons.
        let mut buttons = 0;
        for k in 0..8 {
            let Some(b) = h.ui.bounds(&format!("Chart{k}")) else {
                continue;
            };
            let m = h.ui.bounds_of(&format!("Chart{k}"), "Meter").unwrap();
            buttons += 1;
            assert!(
                m[0] >= b[0] + 2.0 && m[2] <= b[2] - 2.0,
                "{size:?} Chart{k}'s number {m:?} outside its button {b:?}"
            );
        }
        assert!(buttons >= 5, "{size:?}: {buttons} chart buttons");
    }
    ratings::set_mode(ratings::Source::Song);
}

/// Round AF ("Yes, fixed places in rooms too"): a room's row of chart
/// buttons has a place per chart, up to eight, as wide as it was with
/// five: the buttons narrower, never the players panel smaller (since
/// round SLB the wide layout's row is solo's, the panel at the right). Under "Chart ratings: DDI
/// estimate" each button's number to a tenth stays inside its button
/// (smaller where the button is narrow), at the design's size and on a
/// phone held either way.
#[test]
fn a_rooms_chart_row_fits_a_place_per_chart_with_the_estimates_tenths() {
    use ddi_library::manifest::ChartEstimate;
    use ddi_ui::screens::data::{ChartEntry, Difficulty, SelectData, SongEntry};
    use ddi_ui::screens::select::SelectScreen;
    use ddi_ui::state::ratings;
    ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
    ratings::set_mode(ratings::Source::Estimate);
    let decimals = [18.84_f32, 10.04, 19.96, 11.11, 14.27, 17.77, 12.5, 13.33];
    let song = |n: usize| {
        let charts = (0..n)
            .map(|k| {
                let digest = ddi_chart::ChartDigest(500 + 10 * n as u128 + k as u128);
                ratings::remember_estimate(
                    digest,
                    ChartEstimate {
                        decimal: decimals[k],
                        level: decimals[k].round() as u8,
                        scalar: true,
                        studied: true,
                        profile: None,
                    },
                );
                ChartEntry {
                    style: "dance-single".into(),
                    difficulty: [
                        Difficulty::Beginner,
                        Difficulty::Easy,
                        Difficulty::Medium,
                        Difficulty::Hard,
                        Difficulty::Challenge,
                    ]
                    .get(k)
                    .copied()
                    .unwrap_or(Difficulty::Edit),
                    meter: 9,
                    notes: 300,
                    index: k,
                    digest: Some(digest),
                    ..ChartEntry::default()
                }
            })
            .collect();
        SelectData {
            styles: sample::styles(),
            songs: vec![SongEntry {
                id: format!("n{n}"),
                title: format!("Song of {n}"),
                artist: "Artist".into(),
                bpm_text: "150".into(),
                length: 120.0,
                charts,
                ..SongEntry::default()
            }],
            style: Some("dance-single".into()),
            ..SelectData::default()
        }
    };
    let theme = Rc::new(Infinito::new());
    for (size, design) in [
        ([1280.0, 720.0], DESIGN),
        ([844.0, 390.0], COMPACT),
        ([390.0, 844.0], COMPACT),
    ] {
        let mut row_of_five: Option<[f32; 4]> = None;
        let mut panel_of_five: Option<[f32; 4]> = None;
        for n in [5, 6, 7, 8] {
            let env = env(&theme);
            let mut h = harness(size, design);
            let room = ddi_ui::state::room::RoomClient::shared(0, 1);
            room.borrow_mut().set_rules_seen(true);
            h.push(
                SelectScreen::new(
                    env.clone(),
                    song(n),
                    None,
                    Rc::new(|_, _, _: &Env, _| {}),
                    Rc::new(|_, _| {}),
                )
                .with_room(room, Rc::new(|_, _| {})),
            );
            h.run(0.6);
            let what = format!("{size:?} {n} charts");
            let texts = h.texts();
            let mut buttons = Vec::new();
            for (k, decimal) in decimals.iter().enumerate() {
                let Some(b) = h.ui.bounds(&format!("Chart{k}")) else {
                    continue;
                };
                let m = h.ui.bounds_of(&format!("Chart{k}"), "Meter").unwrap();
                let want = format!("{decimal:.1}");
                assert!(texts.contains(&want), "{what}: no {want} in {texts:?}");
                assert!(
                    m[0] >= b[0] + 2.0 && m[2] <= b[2] - 2.0,
                    "{what}: Chart{k}'s number {m:?} outside its button {b:?}"
                );
                buttons.push(b);
            }
            assert_eq!(buttons.len(), n, "{what}: a place per chart");
            for pair in buttons.windows(2) {
                assert!(pair[0][2] <= pair[1][0], "{what}: {pair:?}");
            }
            let row = [buttons[0][0], buttons[0][1], buttons[n - 1][2], buttons[0][3]];
            eprintln!(
                "{what}: buttons {:.1} wide, the row {:.1} to {:.1}",
                buttons[0][2] - buttons[0][0],
                row[0],
                row[2]
            );
            // The row spans what five did; the panel is as it was.
            match row_of_five {
                None => row_of_five = Some(row),
                Some(five) => {
                    assert!(
                        (row[0] - five[0]).abs() < 0.5 && (row[2] - five[2]).abs() < 0.5,
                        "{what}: the row {row:?}, five's {five:?}"
                    );
                }
            }
            let panel = h.ui.bounds("RoomPlayers");
            assert_eq!(panel.is_some(), design == DESIGN, "{what}: the panel");
            if let Some(panel) = panel {
                // The panel at the screen's right (round SLB), past the
                // song's side and its row of buttons.
                assert!(panel[0] >= row[2], "{what}: {row:?} {panel:?}");
                match panel_of_five {
                    None => panel_of_five = Some(panel),
                    Some(five) => assert_eq!(panel, five, "{what}: the panel moved"),
                }
            }
        }
    }
    ratings::set_mode(ratings::Source::Song);
}

/// The song's title runs past the song side's right edge into the width
/// the list's curve leaves clear at its height, and never over a row of
/// the list wherever it is scrolled (every song here has the same long
/// title, so the title shown is that one at every place).
#[test]
fn a_long_title_uses_the_lists_clear_width_and_never_meets_a_row() {
    use ddi_ui::screens::select::SelectScreen;
    assert!(ddi_l10n::force("en"));
    let theme = Rc::new(Infinito::new());
    let env = env(&theme);
    let mut d = sample::select();
    for s in &mut d.songs {
        s.title = "The Extraordinarily Long Title of a Song That Never Seems to End (Extended Mix)".into();
    }
    let mut h = harness([1280.0, 720.0], DESIGN);
    h.push(SelectScreen::new(
        env.clone(),
        d,
        Some("some-things-must"),
        Rc::new(|_, _, _: &Env, _| {}),
        Rc::new(|_, _| {}),
    ));
    h.run(0.6);
    let side_right = 32.0 + 528.0;
    let mut past = false;
    for step in 0..30 {
        let title = h.ui.bounds_of("Info", "Title").expect("the title");
        past |= title[2] > side_right + 20.0;
        for k in 0..60 {
            let Some(row) = h.ui.bounds(&format!("Wheel#{k}")) else {
                continue;
            };
            if row[3] <= row[1] || row[2] <= row[0] {
                continue;
            }
            let apart = title[2] <= row[0] || row[2] <= title[0] || title[3] <= row[1] || row[3] <= title[1];
            assert!(apart, "step {step}: the title {title:?} meets row {k} {row:?}");
        }
        h.key("ArrowDown", "ArrowDown");
        h.run(if step % 3 == 0 { 0.05 } else { 0.4 });
    }
    assert!(past, "the title used the list's clear width");
    ddi_l10n::unforce();
}

/// The header's wordmark is asked for at the side its image is drawn at,
/// so it is sharp where no larger copy is loaded (a room's song select
/// opened directly, with no start menu's title before it); round ST3's
/// pictures showed it blurred: it was asked for at the header's height.
#[test]
fn the_headers_wordmark_is_asked_for_at_its_drawn_side() {
    let theme = Rc::new(Infinito::new());
    let env = env(&theme);
    let mut h = harness([1280.0, 720.0], DESIGN);
    h.push(sample::select_screen(&env, None));
    h.run(0.5);
    let mark = h.ui.actor("Wordmark").expect("the wordmark").clone();
    let mut sprites = Vec::new();
    fn walk(a: &Actor, out: &mut Vec<ddi_actor::Sprite>) {
        match &a.kind {
            Kind::Sprite(s) => out.push(s.clone()),
            Kind::Frame(c) => c.iter().for_each(|c| walk(c, out)),
            _ => {}
        }
    }
    walk(&mark, &mut sprites);
    assert!(!sprites.is_empty());
    for s in &sprites {
        let source = h.ui.texture_source(s.texture).expect("its image");
        assert_eq!(&*source.source, "title/dosis.png");
        // Drawn this wide: the image is that wide (each sprite a band).
        assert!(
            source.side >= s.frame_size[0],
            "asked at {} for {} drawn wide",
            source.side,
            s.frame_size[0]
        );
    }
    // The preload asks for the same.
    let vp = ddi_actor::screen::VirtualScreen::new(DESIGN, 1280.0 / 720.0);
    let preload = ddi_ui::screens::essential_images(&env, vp);
    let side = preload
        .iter()
        .filter(|i| &*i.source == "title/dosis.png")
        .map(|i| i.side)
        .fold(0.0f32, f32::max);
    assert!(side >= sprites[0].frame_size[0], "{preload:?}");
}

/// The results' song timing editor follows its words as measured: a
/// face wider than the screen's own measure (a system's; here 2.4 times
/// the test's half an em, so Japanese at 1.2 ems and the numbers at 1.2)
/// keeps the label off −1 by the bar's gap and the value
/// between −1 and +1, in Japanese wide and upright; our faces leave it
/// where it was built (`ddi_ui::screens::results::place_measured`).
#[test]
fn the_timing_editor_follows_its_measured_words() {
    use ddi_actor::text::{FixedMeasure, RunMetrics, TextMeasure, TextStyle};
    use ddi_ui::screens::results::{ResultsActions, ResultsScreen};
    /// Every character `k` times [`FixedMeasure`]'s.
    struct Wider(f32);
    impl TextMeasure for Wider {
        fn measure(&mut self, text: &str, style: &TextStyle) -> RunMetrics {
            let mut m = FixedMeasure.measure(text, style);
            m.advance *= self.0;
            m.ink[2] *= self.0;
            m
        }
    }
    assert!(ddi_l10n::set_language("ja"));
    ddi_l10n::set_advanced(false);
    let theme = Rc::new(Infinito::new());
    for (size, design) in [([1280.0, 720.0], DESIGN), ([390.0, 844.0], COMPACT)] {
        for k in [1.0, 2.4] {
            let mut ui = ddi_ui::Ui::new(design, TextMode::Own, false);
            let env = env(&theme);
            env.reduced_motion.set(true);
            ui.push(ResultsScreen::new(env, sample::results(), ResultsActions::default()));
            ui.handle(ddi_ui::event::UiEvent::Resize { size, ratio: 1.0 });
            for _ in 0..40 {
                ui.update(1.0 / 60.0);
            }
            // Measured, placed; then measured again as the next frame does.
            ui.draw(&mut Wider(k));
            ui.draw(&mut Wider(k));
            let b = |n: &str| ui.bounds(n).unwrap_or_else(|| panic!("{n}"));
            let (label, down, value, up) = (
                b("OffsetLabel"),
                b("OffsetDown"),
                b("OffsetValue"),
                b("OffsetUp"),
            );
            // The layout's scale: −1 is 44 wide in it.
            let s = (down[2] - down[0]) / 44.0;
            let at = format!("{size:?} ×{k}");
            assert!(label[2] + 12.0 * s <= down[0] + 0.01, "{at}: {label:?} {down:?}");
            assert!(down[2] + 9.0 * s <= value[0] + 0.01, "{at}: {down:?} {value:?}");
            assert!(value[2] + 9.0 * s <= up[0] + 0.01, "{at}: {value:?} {up:?}");
        }
    }
    ddi_l10n::set_advanced(true);
    assert!(ddi_l10n::set_language("en"));
}
