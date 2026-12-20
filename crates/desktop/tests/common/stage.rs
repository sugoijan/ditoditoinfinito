//! A battle stage's results offscreen: the song a practice room's stages
//! are picked from, the room of named CPUs, a stage played and reported
//! in a given order, the theme's environment and UI, and what the debug
//! state says of the standings.

use std::cell::RefCell;
use std::rc::Rc;

use ddi_room::{Finish, Finisher, OpponentSpec, ParticipantId, RunDetail};
use ddi_ui::Ui;
use ddi_ui::event::UiEvent;
use ddi_ui::screens::Env;
use ddi_ui::screens::data::{ChartEntry, Difficulty, SongEntry};
use ddi_ui::screens::results::StageView;
use ddi_ui::state::room::{AttackSummary, RoomClient, SharedRoom, StageOrder};

/// The song every stage is played on: one Hard Single chart.
pub fn song() -> SongEntry {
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
/// development room's), with or without `attacks`.
pub fn room(stages: u16, cpus: usize, attacks: bool) -> SharedRoom {
    let room = if cpus > 8 {
        Rc::new(RefCell::new(RoomClient::development(0, 1, cpus as u16)))
    } else {
        RoomClient::shared(0, 1)
    };
    room.borrow_mut().set_rules_seen(true);
    let mut rules = room.borrow().rules().clone();
    rules.set_attacks(attacks);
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

/// How a stage is played ([`play`]).
#[derive(Clone, Copy, Default)]
pub struct How {
    /// Watched by the player, who is not in it.
    pub watched: bool,
    /// The last starter out, the others surviving (else all survive).
    pub last_out: bool,
    /// The player's own battle summed up (attacks sent to the first and
    /// third CPUs, taken from the second, four shocks).
    pub summary: bool,
}

/// The room's next stage played: `order` the starters from first to last
/// (0 the player, then the CPUs as seated; the player left out where
/// watched), each one's detail `detail(place, starter, out)`.
pub fn play(
    room: &SharedRoom,
    order: &[usize],
    how: How,
    detail: &dyn Fn(usize, usize, bool) -> RunDetail,
) -> StageOrder {
    let mut r = room.borrow_mut();
    let s = song();
    r.pick(&s, &s.charts[0]).unwrap();
    for job in r.take_load_jobs() {
        r.finish_load(&job, Ok(()));
    }
    if !how.watched {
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
        .filter(|&i| !(how.watched && i == 0))
        .collect();
    let out = |place: usize| how.last_out && place == order.len() - 1;
    let ranking: Vec<Vec<Finisher>> = order
        .iter()
        .enumerate()
        .map(|(place, &i)| {
            vec![Finisher {
                participant: id(i),
                finish: if out(place) {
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
        .map(|(place, &i)| (id(i), detail(place, i, out(place))))
        .collect();
    r.report_played(
        stage.stage,
        ddi_room::Run::Forfeit,
        ranking,
        how.watched,
        details,
    )
    .unwrap();
    if how.summary {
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

/// The theme's environment, its words as they are given.
pub fn env() -> (Env, Rc<ddi_theme::Infinito>) {
    let look = Rc::new(ddi_theme::Infinito::new());
    let env = Env::new(look.clone(), Rc::new(|s: &str| s.to_string()));
    (env, look)
}

/// The theme's UI for a window of `size`, no focus ring, not resized yet.
pub fn ui_for(look: &ddi_theme::Infinito, size: [u32; 2]) -> Ui {
    let css = [size[0] as f32, size[1] as f32];
    let design = ddi_ui::screens::design_for(look, css);
    let mut ui = Ui::new(design, ddi_ui::TextMode::Own, false);
    ui.set_focus_ring(false);
    ui
}

/// [`ui_for`], resized to `size`.
pub fn ui_sized(look: &ddi_theme::Infinito, size: [u32; 2]) -> Ui {
    let mut ui = ui_for(look, size);
    ui.handle(UiEvent::Resize {
        size: [size[0] as f32, size[1] as f32],
        ratio: 1.0,
    });
    ui
}

/// What the debug state says of the standings.
pub fn view(env: &Env) -> StageView {
    env.state.borrow().stage.clone().expect("the standings")
}
