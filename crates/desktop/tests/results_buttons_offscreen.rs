//! The results' buttons as round RB words them (the maintainer,
//! 2026-12-10): each kind of results (a play just finished, a replay
//! just watched, a kept play, a summary, a stage) laid out in the game's
//! theme at 1280×720, 844×390 and on a phone held upright (390×844), in
//! English and Japanese, its text measured by the window's own
//! rasterizer: each button says its word whole, unsqueezed and uncut,
//! inside the screen, apart from the others. Without a GPU adapter (CI)
//! only the pictures are skipped. `DDI_OFFSCREEN_PPM=<dir>` keeps them
//! (`results-bar-<kind>-<w>x<h>-<lang>.png`).

mod common;
use std::rc::Rc;

use ddi_actor::Kind;
use ddi_ui::Ui;
use ddi_ui::event::UiEvent;
use ddi_ui::screens::data::ResultsKind;
use ddi_ui::screens::results::{ActionFn, ResultsActions, ResultsScreen};
use ddi_ui::screens::{Env, sample};

const BUTTONS: [&str; 3] = ["Retry", "WatchReplay", "SongList"];

/// The label `name`'s button shows, measured: its text, whether it was
/// squeezed or cut, its width and the button's.
fn label(ui: &Ui, name: &str) -> Option<(String, f32, bool, [f32; 4])> {
    let button = ui.actor(name)?;
    let path = ddi_ui::hit::find(button, "Label")?;
    let Kind::Text(t) = &ddi_ui::hit::actor_at(button, &path)?.kind else {
        return None;
    };
    let m = t
        .metrics()
        .unwrap_or_else(|| panic!("{name}'s label is not measured"));
    let whole = t.shown().as_ref() == t.text() && t.squeeze() >= 1.0;
    Some((t.text().to_string(), m.advance, whole, ui.bounds(name)?))
}

#[test]
fn the_results_buttons_fit_in_both_languages() {
    let mut pictures = common::gpu::Pictures::new();
    let kinds = [
        ("play", ResultsKind::Play),
        ("replay", ResultsKind::Replay),
        ("kept", ResultsKind::Kept),
        ("summary", ResultsKind::Summary),
        ("stage", ResultsKind::Stage),
    ];
    for lang in ["en", "ja"] {
        assert!(ddi_l10n::set_language(lang));
        ddi_l10n::set_advanced(false);
        for (what, kind) in kinds {
            for size in [[1280u32, 720u32], [844, 390], [390, 844]] {
                let css = [size[0] as f32, size[1] as f32];
                let look = Rc::new(ddi_theme::Infinito::new());
                let env = Env::new(look.clone(), Rc::new(|s: &str| s.to_string()));
                env.reduced_motion.set(true);
                let mut data = sample::results();
                match kind {
                    ResultsKind::Replay | ResultsKind::Kept => {
                        ddi_ui::screens::play::mark_replay(&mut data, kind, "");
                    }
                    ResultsKind::Summary => {
                        data.kind = kind;
                        data.offset = None;
                    }
                    _ => data.kind = kind,
                }
                let noop = || Some(Rc::new(|_: &Env, _: &mut ddi_ui::Cx| {}) as ActionFn);
                let actions = ResultsActions {
                    retry: noop(),
                    song_list: noop(),
                    replay: noop(),
                    ..ResultsActions::default()
                };
                let design = ddi_ui::screens::design_for(&*look, css);
                let mut ui = Ui::new(design, ddi_ui::TextMode::Own, false);
                ui.set_focus_ring(false);
                ui.push(ResultsScreen::new(env.clone(), data, actions));
                ui.handle(UiEvent::Resize {
                    size: css,
                    ratio: 1.0,
                });
                for _ in 0..90 {
                    ui.update(1.0 / 60.0);
                }
                let picture = pictures.draw(&mut ui, size);
                if let Some(pixels) = &picture {
                    common::shot(
                        &format!("results-bar-{what}-{}x{}-{lang}.png", size[0], size[1]),
                        pixels,
                        size,
                    );
                }
                let vp = ui.viewport().screen;
                let shown: Vec<_> = BUTTONS
                    .iter()
                    .filter_map(|n| label(&ui, n).map(|l| (*n, l)))
                    .collect();
                let line: Vec<String> = shown
                    .iter()
                    .map(|(n, (text, advance, _, b))| {
                        format!(
                            "{n} “{text}” {:.0}/{:.0} at {:.0},{:.0}",
                            advance,
                            b[2] - b[0],
                            b[0],
                            b[1]
                        )
                    })
                    .collect();
                eprintln!(
                    "{lang} {what} {}x{}: {}",
                    size[0],
                    size[1],
                    line.join(" · ")
                );
                assert!(
                    shown.iter().any(|(n, _)| *n == "SongList"),
                    "{lang} {what} {size:?}"
                );
                for (n, (text, advance, whole, b)) in &shown {
                    assert!(
                        *whole,
                        "{lang} {what} {size:?}: {n} “{text}” squeezed or cut"
                    );
                    assert!(
                        *advance <= b[2] - b[0] - 12.0 + 0.5,
                        "{lang} {what} {size:?}: {n} “{text}” {advance} in {b:?}"
                    );
                    assert!(
                        b[0] >= -1.0 && b[2] <= vp.width + 1.0,
                        "{lang} {what} {size:?}: {n} {b:?} past the screen's sides"
                    );
                }
                for (i, (n, (_, _, _, a))) in shown.iter().enumerate() {
                    for (m, (_, _, _, o)) in &shown[i + 1..] {
                        let apart = a[2] <= o[0] || o[2] <= a[0] || a[3] <= o[1] || o[3] <= a[1];
                        assert!(apart, "{lang} {what} {size:?}: {n} {a:?} over {m} {o:?}");
                    }
                }
            }
        }
    }
    ddi_l10n::set_advanced(true);
    assert!(ddi_l10n::set_language("en"));
}
