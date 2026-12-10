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

/// The song timing editor's parts and the bar's buttons, in the order
/// they stand.
const EDITOR: [&str; 9] = [
    "OffsetLabel",
    "OffsetDown",
    "OffsetValue",
    "OffsetUp",
    "UseMean",
    "ResetOffset",
    "Retry",
    "WatchReplay",
    "SongList",
];

/// The editor's states a play's results show it in: as the sample has it
/// (nothing set, this play suggesting −2 ms), an offset set and this play
/// suggesting another (both of its buttons), and an offset set that this
/// play agrees with (Reset alone).
fn editor_states() -> [(&'static str, ddi_ui::screens::data::SongOffset); 3] {
    use ddi_ui::screens::data::SongOffset;
    [
        (
            "sample",
            SongOffset {
                played: 0.0,
                current: 0.0,
                suggested: Some(-0.002),
            },
        ),
        (
            "both",
            SongOffset {
                played: 0.0,
                current: 0.012,
                suggested: Some(-0.018),
            },
        ),
        (
            "reset",
            SongOffset {
                played: 0.0,
                current: 0.005,
                suggested: None,
            },
        ),
    ]
}

/// A play's results in `lang` at `size` with the editor in `state`, laid
/// out by the window's own rasterizer (and drawn, where there is a GPU).
fn editor_ui(
    pictures: &mut common::gpu::Pictures,
    lang: &str,
    state: ddi_ui::screens::data::SongOffset,
    size: [u32; 2],
) -> (Ui, Option<Vec<u8>>) {
    assert!(ddi_l10n::set_language(lang));
    ddi_l10n::set_advanced(false);
    let css = [size[0] as f32, size[1] as f32];
    let look = Rc::new(ddi_theme::Infinito::new());
    let env = Env::new(look.clone(), Rc::new(|s: &str| s.to_string()));
    env.reduced_motion.set(true);
    let mut data = sample::results();
    data.offset = Some(state);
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
    (ui, picture)
}

/// Where each of [`EDITOR`]'s parts stands, `name x0,y0..x1,y1`, a
/// tenth of a pixel.
fn editor_places(ui: &Ui) -> Vec<String> {
    EDITOR
        .iter()
        .filter_map(|n| {
            let b = ui.bounds(n)?;
            Some(format!(
                "{n} {:.1},{:.1}..{:.1},{:.1}",
                b[0], b[1], b[2], b[3]
            ))
        })
        .collect()
}

/// The editor in English as it stood before round FU laid it out from
/// its words' widths, in the states where it fitted then: a change to
/// the row's layout must leave these exactly as they are.
#[test]
fn the_timing_editor_keeps_its_english_places() {
    let mut pictures = common::gpu::Pictures::new();
    let mut out = Vec::new();
    for size in [[1280u32, 720u32], [844, 390], [390, 844]] {
        for (what, state) in editor_states() {
            if what == "both" {
                // It never fitted beside the buttons.
                continue;
            }
            let (ui, _) = editor_ui(&mut pictures, "en", state, size);
            out.push(format!(
                "{}x{} {what}: {}",
                size[0],
                size[1],
                editor_places(&ui).join(" · ")
            ));
        }
    }
    ddi_l10n::set_advanced(true);
    let got = out.join("\n");
    eprintln!("{got}");
    assert_eq!(got, ENGLISH_PLACES);
}

const ENGLISH_PLACES: &str = "\
1280x720 sample: OffsetLabel 464.0,612.6..546.5,631.4 · OffsetDown 582.0,600.0..626.0,644.0 · OffsetValue 647.0,609.5..695.0,634.5 · OffsetUp 716.0,600.0..760.0,644.0 · UseMean 772.0,600.0..972.5,644.0 · Retry 1012.0,598.0..1124.0,646.0 · WatchReplay 464.0,12.0..594.0,52.0 · SongList 1136.0,598.0..1248.0,646.0\n\
1280x720 reset: OffsetLabel 464.0,612.6..546.5,631.4 · OffsetDown 582.0,600.0..626.0,644.0 · OffsetValue 641.0,609.5..701.0,634.5 · OffsetUp 716.0,600.0..760.0,644.0 · ResetOffset 772.0,600.0..837.5,644.0 · Retry 1012.0,598.0..1124.0,646.0 · WatchReplay 464.0,12.0..594.0,52.0 · SongList 1136.0,598.0..1248.0,646.0\n\
844x390 sample: OffsetLabel 12.0,350.6..57.0,369.4 · OffsetDown 76.0,338.0..120.0,382.0 · OffsetValue 141.0,347.5..189.0,372.5 · OffsetUp 210.0,338.0..254.0,382.0 · UseMean 266.0,338.0..466.5,382.0 · Retry 596.0,336.0..708.0,384.0 · WatchReplay 142.0,6.0..272.0,46.0 · SongList 720.0,336.0..832.0,384.0\n\
844x390 reset: OffsetLabel 12.0,350.6..57.0,369.4 · OffsetDown 76.0,338.0..120.0,382.0 · OffsetValue 135.0,347.5..195.0,372.5 · OffsetUp 210.0,338.0..254.0,382.0 · ResetOffset 266.0,338.0..331.5,382.0 · Retry 596.0,336.0..708.0,384.0 · WatchReplay 142.0,6.0..272.0,46.0 · SongList 720.0,336.0..832.0,384.0\n\
390x844 sample: OffsetLabel 21.1,1666.8..100.2,1699.7 · OffsetDown 133.6,1644.6..211.0,1721.9 · OffsetValue 247.9,1661.3..332.3,1705.2 · OffsetUp 369.2,1644.6..446.6,1721.9 · UseMean 467.7,1644.6..820.3,1721.9 · Retry 158.2,1735.6..355.2,1820.0 · WatchReplay 376.3,1735.6..604.9,1820.0 · SongList 626.0,1735.6..822.9,1820.0\n\
390x844 reset: OffsetLabel 21.1,1666.8..100.2,1699.7 · OffsetDown 133.6,1644.6..211.0,1721.9 · OffsetValue 237.4,1661.3..342.9,1705.2 · OffsetUp 369.2,1644.6..446.6,1721.9 · ResetOffset 467.7,1644.6..582.9,1721.9 · Retry 158.2,1735.6..355.2,1820.0 · WatchReplay 376.3,1735.6..604.9,1820.0 · SongList 626.0,1735.6..822.9,1820.0";

/// The song timing editor in English, Japanese and the pseudo-language
/// (40% longer) at 1280×720, 844×390 and upright (390×844), in each of
/// [`editor_states`], laid out by the window's own rasterizer: its label
/// and its buttons' words whole, the label never under a button, every
/// part inside the screen, and the gap the bar's buttons keep (12 at the
/// layout's scale) between the editor's buttons and the bar's. Its −1
/// and +1 always show; what gives way (`ResultsScreen::editor_fit`) is
/// in More.
/// `DDI_OFFSCREEN_PPM=<dir>` keeps the pictures
/// (`results-timing-<state>-<w>x<h>-<lang>.png`).
#[test]
fn the_timing_editor_fits_in_every_language() {
    let mut pictures = common::gpu::Pictures::new();
    let mut failures = Vec::new();
    for lang in ["en", "ja", "qps-ploc"] {
        for size in [[1280u32, 720u32], [844, 390], [390, 844]] {
            for (what, state) in editor_states() {
                let (ui, picture) = editor_ui(&mut pictures, lang, state, size);
                if let Some(pixels) = &picture {
                    common::shot(
                        &format!("results-timing-{what}-{}x{}-{lang}.png", size[0], size[1]),
                        pixels,
                        size,
                    );
                }
                let at = format!("{lang} {what} {}x{}", size[0], size[1]);
                eprintln!("{at}: {}", editor_places(&ui).join(" · "));
                let vp = ui.viewport().screen;
                let down = ui.bounds("OffsetDown").expect("−1");
                assert!(ui.bounds("OffsetUp").is_some(), "{at}: +1");
                // The layout's scale: −1 is 44 wide in it.
                let k = (down[2] - down[0]) / 44.0;
                let parts: Vec<(&str, [f32; 4])> = EDITOR
                    .iter()
                    .filter_map(|n| ui.bounds(n).map(|b| (*n, b)))
                    .collect();
                let wanted_mean = state
                    .suggested
                    .is_some_and(|s| (s - state.current).abs() >= 0.001);
                let wanted_reset = state.current != 0.0;
                // English keeps every button; Japanese keeps Match this
                // play, and Reset beside it but where both cannot stand
                // beside the bar's buttons (upright they have a row).
                let upright = size[0] < size[1];
                let keeps = |both: bool| lang == "en" || (lang == "ja" && (!both || upright));
                if wanted_mean && keeps(false) && ui.bounds("UseMean").is_none() {
                    failures.push(format!("{at}: Match this play left the bar"));
                }
                if wanted_reset && keeps(wanted_mean) && ui.bounds("ResetOffset").is_none() {
                    failures.push(format!("{at}: Reset left the bar"));
                }
                for (n, b) in &parts {
                    if b[0] < -1.0 || b[2] > vp.width + 1.0 {
                        failures.push(format!("{at}: {n} {b:?} past the screen's sides"));
                    }
                }
                // The label's words whole, and its buttons'.
                let words = ui
                    .actor("OffsetLabel")
                    .and_then(|a| match &a.kind {
                        Kind::Text(t) => Some((
                            t.shown().as_ref() == t.text() && t.squeeze() >= 1.0,
                            t.text().to_string(),
                        )),
                        _ => None,
                    })
                    .expect("the label");
                if !words.0 {
                    failures.push(format!("{at}: the label “{}” squeezed or cut", words.1));
                }
                for n in ["UseMean", "ResetOffset"] {
                    if let Some((text, advance, whole, b)) = label(&ui, n)
                        && (!whole || advance * k > b[2] - b[0] - 12.0 * k + 0.5)
                    {
                        failures.push(format!("{at}: {n} “{text}” {advance} in {b:?}"));
                    }
                }
                // On a row, every part the bar's gap from the next (the
                // label clear of every button).
                for (i, (n, a)) in parts.iter().enumerate() {
                    for (m, o) in &parts[i + 1..] {
                        let rows = a[1] < o[3] && o[1] < a[3];
                        let gap = (o[0] - a[2]).max(a[0] - o[2]);
                        // The value keeps its own room from −1 and +1.
                        let need = if *n == "OffsetValue" || *m == "OffsetValue" {
                            9.0 * k - 0.5
                        } else {
                            12.0 * k - 0.5
                        };
                        if rows && gap < need {
                            failures.push(format!("{at}: {n} {a:?} and {m} {o:?} {gap} apart"));
                        }
                    }
                }
            }
        }
    }
    ddi_l10n::set_advanced(true);
    assert!(ddi_l10n::set_language("en"));
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
