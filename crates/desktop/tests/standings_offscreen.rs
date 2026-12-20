//! A stage's Standings with nine starters who all finished on another
//! chart than the picked one (a match's Adaptive charts), drawn offscreen
//! on this machine's GPU in the game's theme at 1280×720 and 844×390:
//! each name keeps its room and the mark of the chart they finished on
//! ("↑ Challenge") goes on the line under it where the line is tall
//! enough, else after it, giving way down to its arrow. Without a GPU adapter (CI)
//! only the pictures are skipped: the rest is checked all the same. `DDI_OFFSCREEN_PPM=<dir>` keeps the
//! pictures (`standings-stepped-<w>x<h>-<lang>.ppm`).

mod common;
use ddi_room::RunDetail;
use ddi_ui::Ui;
use ddi_ui::event::UiEvent;
use ddi_ui::screens::data::ResultsKind;
use ddi_ui::screens::results::{ResultsActions, ResultsScreen};
use ddi_ui::screens::{Env, sample};
use ddi_ui::state::room::StageOrder;
use common::online::{drawn, keep};

/// A practice room of two stages against eight named CPUs, the first
/// played and reported: each starter a little worse than the one
/// before, everyone on the harder chart at the end.
fn stage() -> (ddi_ui::state::room::SharedRoom, StageOrder) {
    let room = common::stage::room(2, 8, false);
    let detail = |i: usize| RunDetail {
        percent: Some(9_900 - 250 * i as i32),
        grade: ["AAA", "AA", "A", "B"][i.min(3)].into(),
        life_ppm: 900_000,
        max_combo: 280 - 20 * i as u32,
        tiers: vec![200 - 10 * i as u32, 60, 10 + 5 * i as u32, 5, 2, 1, 2 + i as u32],
        chart: Some("Challenge".into()),
        harder: true,
        ..RunDetail::default()
    };
    let order: Vec<usize> = (0..9).collect();
    let how = common::stage::How::default();
    let stage = common::stage::play(&room, &order, how, &|_, i, _| detail(i));
    (room, stage)
}

#[test]
fn the_standings_give_each_name_its_room_beside_the_mark_of_a_step() {
    let mut pictures = common::gpu::Pictures::new();
    for (size, lang) in [([1280u32, 720u32], "en"), ([844, 390], "en"), ([1280, 720], "ja")] {
        assert!(ddi_l10n::set_language(lang));
        let css = [size[0] as f32, size[1] as f32];
        let (room, order) = stage();
        let look = std::rc::Rc::new(ddi_theme::Infinito::new());
        let env = Env::new(look.clone(), std::rc::Rc::new(|s: &str| s.to_string()));
        env.reduced_motion.set(true);
        let mut data = sample::results();
        data.kind = ResultsKind::Stage;
        let design = ddi_ui::screens::design_for(&*look, css);
        let mut ui = Ui::new(design, ddi_ui::TextMode::Own, false);
        ui.set_focus_ring(false);
        ui.push(
            ResultsScreen::new(env.clone(), data, ResultsActions::default())
                .with_room(room.clone(), order.stage),
        );
        ui.handle(UiEvent::Resize {
            size: css,
            ratio: 1.0,
        });
        for _ in 0..90 {
            ui.update(1.0 / 60.0);
        }
        let view = env.state.borrow().stage.clone().expect("the standings");
        assert_eq!(view.rows.len(), 9);
        assert!(view.rows.iter().all(|r| r.stepped.as_deref().is_some()));
        if let Some(pixels) = pictures.draw(&mut ui, size) {
            keep("standings-stepped", size, lang, &pixels);
            // Something drawn where the table is.
            assert!(drawn(&pixels, size, [0.4, 0.25, 0.95, 0.6]), "{size:?}");
        }
    }
    assert!(ddi_l10n::set_language("en"));
}
