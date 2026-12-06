//! The results' line under a DDI grade (`next-hint-v1`, round GH): a
//! play made up for each kind of smallest step, its line made by the
//! screens' own `ddi_next_grade`, drawn offscreen on this machine's GPU
//! in the game's theme at 1280×720 and on a phone held upright (390×844),
//! in English and Japanese (and the longest in `qps-ploc`). Without a GPU
//! adapter (CI) only the pictures are skipped: the lines are checked all
//! the same. `DDI_OFFSCREEN_PPM=<dir>` keeps the pictures
//! (`next-grade-<kind>-<w>x<h>-<lang>.png`).

mod common;
use ddi_chart::{Chart, Difficulty, Note, NoteKind, Song, Tick, TimingMap};
use ddi_engine::Judgement;
use ddi_engine::player::{PlayOptions, Player, Results};
use ddi_engine::rules::ddi::{self, DdiOptions, DdiResult, DdiScoreView, Lamp};
use ddi_engine::rules::ddi_hint::{Breaker, Course};
use ddi_engine::rules::{Ruleset, Tally};
use ddi_ui::Ui;
use ddi_ui::event::UiEvent;
use ddi_ui::screens::play::{ddi_next_grade, shown_names};
use ddi_ui::screens::results::{ResultsActions, ResultsScreen};
use ddi_ui::screens::{Env, sample};
use common::online::drawn;

/// A DDI play's results made up from `spec`, as the engine would make
/// them: `A` an Absolute, `1` an Amazing outside it, `2` to `5` the
/// tiers below, `M` a miss, `x` a mine stepped on, `d` a hold let go
/// (`d3`: three units lost), `h` a hold kept, `b` a Boo; `*n` repeats.
fn ddi_play(spec: &str, rules: &Ruleset) -> Results {
    let song = Song::generated(
        "Next",
        TimingMap::constant(60.0, 0.0),
        Chart::plain(
            "dance-single",
            Difficulty::Hard,
            9,
            vec![Note::new(Tick(48), 0, NoteKind::Tap)],
        ),
        "test",
    );
    let mut p = Player::new(&song, 0, rules.fresh(), PlayOptions::default());
    p.start(0.0, 0.0);
    p.update_at(100.0);
    let mut r = p.results();
    let mut t = Tally::default();
    let mut course = Course::new();
    let (mut points, mut units) = (0i64, 0i64);
    for word in spec.split_whitespace() {
        let (what, n) = word
            .split_once('*')
            .map_or((word, 1), |(w, n)| (w, n.parse().unwrap()));
        for _ in 0..n {
            let c = what.chars().next().unwrap();
            let tier = match c {
                'A' | '1' => Some(Judgement::W1),
                '2' => Some(Judgement::W2),
                '3' => Some(Judgement::W3),
                '4' => Some(Judgement::W4),
                '5' => Some(Judgement::W5),
                'M' => Some(Judgement::Miss),
                _ => None,
            };
            if let Some(j) = tier {
                t.taps[j.index()] += 1;
                t.w0 += u32::from(c == 'A');
                points += ddi::TAP_POINTS[j.index()];
                if j <= Judgement::W3 {
                    course.continued();
                } else {
                    course.broke(Breaker::Tap(j));
                }
                continue;
            }
            match c {
                'x' => {
                    t.mine_hit += 1;
                    points += ddi::MINE_POINTS;
                    course.broke(Breaker::Mine);
                }
                'd' => {
                    let lost = what[1..].parse().unwrap_or(1);
                    t.let_go += 1;
                    units += i64::from(lost);
                    course.let_go(lost);
                }
                'h' => {
                    t.held += 1;
                    t.hold_units += 1;
                    units += 1;
                    points += ddi::UNIT_POINTS;
                }
                'b' => {
                    t.boo += 1;
                    points += ddi::BOO_POINTS;
                }
                _ => panic!("{c}"),
            }
        }
    }
    let taps = t.total_taps();
    let view = DdiScoreView::of(points, 50 * (i64::from(taps) + units), t.w0)
        .with_max(ddi::full_combo_points(taps))
        .with_combo(course.combo_part());
    r.tally = t;
    r.score.percent = Some(view.fraction());
    r.score.ddi = Some(view);
    r.grade = ddi::grade(&r.score, &t, false).into();
    r.ddi = Some(DdiResult {
        lamp: Lamp::of(&t, false, 0),
        sides: [[0, 0]; 6],
    });
    r.course = Some(course);
    r
}

#[test]
fn each_kind_of_next_letter_line_is_drawn_on_one_line() {
    let rules = ddi::ruleset(&DdiOptions::default());
    let boos = ddi::ruleset(&DdiOptions {
        boos: true,
        ..DdiOptions::default()
    });
    // Each kind where it is the smallest step (the engine's examples).
    let kinds: [(&str, &str, &Ruleset); 12] = [
        ("absolute", "A*40 1 2 A*40", &rules),
        ("absolute-all", "A*91 d A*26", &rules),
        ("full-combo-and", "A*13 h 4 h A*51 2*49 3 1", &rules),
        ("full-combo", "1 A*51 5 A*67", &rules),
        ("mines", "A*88 x x A*30", &rules),
        ("dropped", "A*15 d A*83 d A*16", &rules),
        ("fewer", "4 A*49 M A*52 1 d d3 2*10", &rules),
        ("fewer-good", "x 4 A*71 4 A*48 x", &rules),
        ("more", "2 2 A*84 3*14 A*26", &rules),
        ("more-amazing", "A*24 2 A*86 d 3*6", &rules),
        ("more-top", "3 A A 3", &rules),
        ("boos", "h A*116 5 h b", &boos),
    ];
    let mut pictures = common::gpu::Pictures::new();
    let sizes = [[1280u32, 720u32], [390, 844]];
    for lang in ["en", "ja", "qps-ploc"] {
        assert!(ddi_l10n::set_language(lang));
        // Basic, the plain words.
        ddi_l10n::set_advanced(false);
        for (kind, spec, rules) in kinds {
            // The longest English line alone in the pseudo-language.
            if lang == "qps-ploc" && kind != "absolute-all" {
                continue;
            }
            let r = ddi_play(spec, rules);
            let names = shown_names(&rules.names);
            let next = ddi_next_grade(&r, &names, false).expect(kind);
            eprintln!("{lang} {kind}: {} | {next}", r.grade);
            for size in sizes {
                let css = [size[0] as f32, size[1] as f32];
                let look = std::rc::Rc::new(ddi_theme::Infinito::new());
                let env = Env::new(look.clone(), std::rc::Rc::new(|s: &str| s.to_string()));
                env.reduced_motion.set(true);
                let mut data = sample::results();
                data.grade = r.grade.clone();
                data.next_grade = Some(next.clone());
                let design = ddi_ui::screens::design_for(&*look, css);
                let mut ui = Ui::new(design, ddi_ui::TextMode::Own, false);
                ui.set_focus_ring(false);
                ui.push(ResultsScreen::new(env.clone(), data, ResultsActions::default()));
                ui.handle(UiEvent::Resize {
                    size: css,
                    ratio: 1.0,
                });
                for _ in 0..90 {
                    ui.update(1.0 / 60.0);
                }
                if let Some(pixels) = pictures.draw(&mut ui, size) {
                    common::shot(
                        &format!("next-grade-{kind}-{}x{}-{lang}.png", size[0], size[1]),
                        &pixels,
                        size,
                    );
                    assert!(drawn(&pixels, size, [0.0, 0.1, 0.5, 0.6]), "{kind} {size:?}");
                }
            }
        }
    }
    ddi_l10n::set_advanced(true);
    assert!(ddi_l10n::set_language("en"));
}
