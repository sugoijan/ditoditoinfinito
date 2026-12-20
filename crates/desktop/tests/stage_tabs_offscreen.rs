//! Round RT's pictures of a battle stage's results, offscreen on this
//! machine's GPU in the game's theme: each tab at 1280×720, a phone held
//! upright (390×844) and sideways (844×390), with 4 and 11 players,
//! mid-match and after the match's last stage, a one-stage match and a
//! watched stage, in English and (at 1280×720) Japanese. Checked by the
//! debug state; without a GPU adapter (CI) only the pictures are
//! skipped.
//!
//! `DDI_OFFSCREEN_PPM=<dir>` keeps them, named so a case's sort together:
//! `<case>-<w>x<h>-<lang>-<mode>-<n><tab>.png`, the modes Settings →
//! Battle, "Stage results" chooses (`1split`, `2combined`; `0today` were
//! those before the round, the tabs Standings and Graphs alone);
//! `DDI_RT_MODE` names the modes pictured, by commas.

mod common;
use std::cell::RefCell;
use std::rc::Rc;

use ddi_room::{Finish, Finisher, OpponentSpec, ParticipantId, RunDetail};
use ddi_ui::Ui;
use ddi_ui::event::UiEvent;
use ddi_ui::screens::data::{ChartEntry, Difficulty, ResultsKind, SongEntry};
use ddi_ui::screens::results::{ResultsActions, ResultsScreen, StageView};
use ddi_ui::screens::{Env, sample};
use ddi_ui::state::room::{AttackSummary, RoomClient, SharedRoom, StageOrder};

fn song() -> SongEntry {
    SongEntry {
        id: "single".into(),
        title: "Single Song".into(),
        artist: "Artist".into(),
        bpm_text: "150".into(),
        length: 120.0,
        charts: vec![ChartEntry {
            style: "dance-single".into(),
            difficulty: Difficulty::Hard,
            meter: 9,
            notes: 300,
            digest: Some(ddi_chart::ChartDigest(0xabc0)),
            ..ChartEntry::default()
        }],
        ..SongEntry::default()
    }
}

/// A practice room of `stages` stages against `cpus` CPUs (past eight: a
/// development room's), with attacks.
fn room(stages: u16, cpus: usize) -> SharedRoom {
    let room = if cpus > 8 {
        Rc::new(RefCell::new(RoomClient::development(0, 1, cpus as u16)))
    } else {
        RoomClient::shared(0, 1)
    };
    room.borrow_mut().set_rules_seen(true);
    let mut rules = room.borrow().rules().clone();
    rules.set_attacks(true);
    rules.stages = stages;
    if cpus <= 8 {
        rules.seats = rules.seats.max(cpus as u16 + 1);
        let first = rules.cpu.roster[0].clone();
        let names = [
            "Velvet Metronome",
            "Saltglass Rook",
            "Mossy Accordion",
            "Hollow Cadence",
            "Juniper Drift",
            "Quill Sprocket",
            "Plinth Sparrow",
            "Zephyr Abacus",
        ];
        rules.cpu.roster = (0..cpus)
            .map(|n| OpponentSpec {
                name: Some(names[n].into()),
                seed: 100 + n as u64,
                level: (9 - n) as u8,
                ..first.clone()
            })
            .collect();
    }
    room.borrow_mut().save_rules(rules).unwrap();
    room
}

/// How the starter at `place` (from 0) went.
fn detail(place: usize, out: bool) -> RunDetail {
    let p = place as u32;
    RunDetail {
        percent: Some(9_900 - 180 * place as i32),
        grade: if out {
            "F".into()
        } else {
            ["AAA", "AA", "A", "B", "C"][place.min(4)].into()
        },
        life_ppm: if out {
            0
        } else {
            1_000_000 - 40_000 * p.min(20)
        },
        out_at_ms: out.then_some(61_000 + 7_000 * u64::from(p)),
        max_combo: 300u32.saturating_sub(15 * p),
        tiers: vec![220u32.saturating_sub(8 * p), 60, 10 + 3 * p, 5, 2, 1, 2 + p],
        attacks: Some(9u32.saturating_sub(p)),
        received: Some(1 + (p * 3) % 7),
        shocks: Some((p * 5) % 11),
        ..RunDetail::default()
    }
}

/// The room's next stage played: `order` the starters from first to last
/// (0 the player, then the CPUs as seated), the last one out; or watched
/// by the player where `watched`.
fn play(room: &SharedRoom, order: &[usize], watched: bool) -> StageOrder {
    let mut r = room.borrow_mut();
    let s = song();
    r.pick(&s, &s.charts[0]).unwrap();
    for job in r.take_load_jobs() {
        r.finish_load(&job, Ok(()));
    }
    if !watched {
        r.set_ready(true).unwrap();
    }
    let now = r.now_ms() + 3_000;
    r.tick(now);
    let stage = r.take_stage_order().expect("the stage's order");
    let id = |i: usize| match i {
        0 => stage.me,
        i => stage.cpus[i - 1].participant,
    };
    let order: Vec<usize> = order
        .iter()
        .copied()
        .filter(|&i| !(watched && i == 0))
        .collect();
    let last = order.len() - 1;
    let ranking: Vec<Vec<Finisher>> = order
        .iter()
        .enumerate()
        .map(|(place, &i)| {
            vec![Finisher {
                participant: id(i),
                finish: if place == last {
                    Finish::Eliminated
                } else {
                    Finish::Survived
                },
            }]
        })
        .collect();
    let details: Vec<(ParticipantId, RunDetail)> = order
        .iter()
        .enumerate()
        .map(|(place, &i)| {
            let mut d = detail(place, place == last);
            if i == 0 {
                // The player's as their own summary below says.
                (d.attacks, d.received, d.shocks) = (Some(4), Some(2), Some(4));
            }
            (id(i), d)
        })
        .collect();
    r.report_played(
        stage.stage,
        ddi_room::Run::Forfeit,
        ranking,
        watched,
        details,
    )
    .unwrap();
    if !watched {
        let cpu = |k: usize| stage.cpus[k.min(stage.cpus.len() - 1)].participant;
        r.set_stage_summary(
            stage.stage,
            Some(AttackSummary {
                sent: vec![(cpu(0), 3), (cpu(2), 1)],
                taken: vec![(cpu(1), 2)],
                shocks: 4,
                drawn_by_final_attack: false,
            }),
        );
    }
    stage
}

fn ui_for(look: &ddi_theme::Infinito, size: [u32; 2]) -> Ui {
    let css = [size[0] as f32, size[1] as f32];
    let design = ddi_ui::screens::design_for(look, css);
    let mut ui = Ui::new(design, ddi_ui::TextMode::Own, false);
    ui.set_focus_ring(false);
    ui.handle(UiEvent::Resize {
        size: css,
        ratio: 1.0,
    });
    ui
}

fn view(env: &Env) -> StageView {
    env.state.borrow().stage.clone().expect("the standings")
}

/// A case: a room and its stage to show.
struct Case {
    name: &'static str,
    room: SharedRoom,
    stage: StageOrder,
    watched: bool,
}

/// `players` (with the player) in a match of `stages`, its first
/// `played` stages played (the last of them shown).
fn case(name: &'static str, players: usize, stages: u16, played: u16, watched: bool) -> Case {
    let r = room(stages, players - 1);
    if watched {
        r.borrow_mut().set_intent(ddi_room::Intent::Watch).unwrap();
    }
    let mut stage = None;
    for n in 0..played {
        // Each stage another order: the player third, then first, then
        // second.
        let mut order: Vec<usize> = (1..players).collect();
        order.rotate_left(usize::from(n) % (players - 1));
        order.insert([2, 0, 1][usize::from(n) % 3].min(order.len()), 0);
        stage = Some(play(&r, &order, watched));
    }
    Case {
        name,
        room: r,
        stage: stage.unwrap(),
        watched,
    }
}

/// The tabs' names as the debug state says them, and their buttons.
const TABS: [(&str, &str); 4] = [
    ("stage", "Tab.Stage"),
    ("standings", "Tab.Standings"),
    ("stats", "Tab.Stats"),
    ("graphs", "Tab.Graphs"),
];

/// A phone's column scrolled until the tabs are near its top.
fn scroll_to_tabs(ui: &mut Ui) {
    for _ in 0..40 {
        let Some(b) = TABS.iter().find_map(|(_, b)| ui.bounds(b)) else {
            return;
        };
        if b[1] < 140.0 {
            return;
        }
        common::ui::key(ui, "ArrowDown", "ArrowDown");
        common::ui::frames(ui, 0.1);
    }
}

/// `case`'s results at `size` in `lang`, each tab there is pictured
/// (`mode` in the name), at rest.
fn pictures_of(
    pictures: &mut common::gpu::Pictures,
    c: &Case,
    size: [u32; 2],
    lang: &str,
    mode: &str,
) -> StageView {
    assert!(ddi_l10n::set_language(lang));
    let look = Rc::new(ddi_theme::Infinito::new());
    let env = Env::new(look.clone(), Rc::new(|s: &str| s.to_string()));
    let mut ui = ui_for(&look, size);
    let mut data = sample::results();
    data.kind = ResultsKind::Stage;
    let screen = ResultsScreen::new(env.clone(), data, ResultsActions::default())
        .with_room(c.room.clone(), c.stage.stage);
    ui.push(if c.watched { screen.watched() } else { screen });
    // The first tab whatever the session chose before (the keys, once the
    // screen has settled), then at rest.
    common::ui::frames(&mut ui, 1.0);
    for _ in 0..3 {
        common::ui::key(&mut ui, "ArrowLeft", "ArrowLeft");
        common::ui::frames(&mut ui, 0.1);
    }
    common::ui::frames(&mut ui, 4.0);
    let tag = format!("{}-{}x{}-{lang}-{mode}", c.name, size[0], size[1]);
    let first = view(&env);
    assert_eq!(first.reorder, "after", "{tag}");
    for (n, (tab, button)) in TABS.iter().enumerate() {
        if ui.actor(button).is_none() {
            continue;
        }
        // The tab chosen by the keys (Left and Right).
        for _ in 0..4 {
            let now = serde_json::to_value(view(&env).tab).unwrap();
            if now == *tab {
                break;
            }
            let at = TABS.iter().position(|(t, _)| now == *t).unwrap_or(0);
            let key = if at < n { "ArrowRight" } else { "ArrowLeft" };
            common::ui::key(&mut ui, key, key);
            common::ui::frames(&mut ui, 0.3);
        }
        assert_eq!(serde_json::to_value(view(&env).tab).unwrap(), *tab, "{tag}");
        if size[0] < size[1] || size[0] < 900 {
            scroll_to_tabs(&mut ui);
        }
        common::ui::frames(&mut ui, 0.3);
        pictures.shot(&mut ui, size, &format!("{tag}-{n}{tab}.png"));
    }
    view(&env)
}

#[test]
fn a_stages_results_pictured_tab_by_tab() {
    let mut pictures = common::gpu::Pictures::new();
    let sizes = [[1280u32, 720u32], [390, 844], [844, 390]];
    let cases = [
        case("p04-mid", 4, 3, 2, false),
        case("p04-last", 4, 3, 3, false),
        case("p11-mid", 11, 3, 2, false),
        case("p11-last", 11, 3, 3, false),
        case("p04-one", 4, 1, 1, false),
        case("p04-watched", 4, 3, 2, true),
    ];
    let modes = std::env::var("DDI_RT_MODE").unwrap_or_else(|_| "1split,2combined".into());
    for mode in modes.split(',') {
        use ddi_ui::state::settings::{Settings, StageResults};
        let split = !mode.contains("combined");
        let mut settings = Settings::load();
        settings.stage_results = if split {
            StageResults::Split
        } else {
            StageResults::Combined
        };
        settings.save();
        for c in &cases {
            for size in sizes {
                let v = pictures_of(&mut pictures, c, size, "en", mode);
                assert!(v.confirmed, "{}", c.name);
                assert_eq!(v.split, split, "{} {mode}", c.name);
            }
            pictures_of(&mut pictures, c, [1280, 720], "ja", mode);
        }
    }
    assert!(ddi_l10n::set_language("en"));
}
