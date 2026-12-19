//! Settings' Announcer lines (round S10, plan `announcer-revamp`, section
//! 2.24) as the desktop window draws it, offscreen on this machine's GPU,
//! with no sound device: Sound's announcer rows at each of its four values
//! (None, Sparse, Normal, Noisy), in English and Japanese, at Basic and
//! Advanced, and its chooser open; at None the voice's own row stays and
//! its other rows go, as Off's did. Every wait is for a state. Skipped
//! where there is no GPU adapter (CI).
//! `DDI_OFFSCREEN_PPM=<dir>` keeps the pictures
//! (`lines-<level>-<value>-<lang>-1280x720.png`,
//! `lines-<level>-none-voice-<lang>-1280x720.png`, the voice's row at
//! None, and `lines-<level>-chooser-<lang>-1280x720.png`).

mod common;

use common::settings::{FORMAT, close, open_section, phone_ratio, to_row};
use ddi_desktop::gpu::{self, Gpu};
use ddi_ui::state::settings::{AnnouncerLines, Level};

#[test]
fn announcer_lines_in_sound_at_each_value() {
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).unwrap();
    let mut gpu = Gpu::new(device, queue, FORMAT);
    let size = [1280, 720];
    for lang in ["en", "ja"] {
        assert!(ddi_l10n::set_language(lang));
        for (level, word) in [(Level::Basic, "basic"), (Level::Advanced, "advanced")] {
            for lines in AnnouncerLines::ALL {
                common::settings::store(level, lang, |s| {
                    s.language = (lang != "en").then(|| lang.into());
                    s.announcer_lines = lines;
                });
                let mut w =
                    common::settings::settings_window(&mut gpu, size, phone_ratio(size), |w| {
                        w.settle = 24;
                    });
                open_section(&mut gpu, &mut w, "Sound");
                to_row(&mut gpu, &mut w, "announcer_lines");
                let (rows, value) = {
                    let st = w.env.state.borrow();
                    (st.option_rows.clone(), st.value.clone())
                };
                let has = |id: &str| rows.iter().any(|r| r == id);
                assert!(has("announcer") && has("announcer_lines"), "{rows:?}");
                assert_eq!(
                    has("announcer_volume"),
                    lines != AnnouncerLines::None,
                    "{rows:?}"
                );
                let want = match (lang, lines) {
                    ("en", _) => lines.name().to_string(),
                    (_, AnnouncerLines::None) => "なし".into(),
                    (_, AnnouncerLines::Sparse) => "少なめ".into(),
                    (_, AnnouncerLines::Normal) => "ノーマル".into(),
                    (_, AnnouncerLines::Noisy) => "多め".into(),
                };
                assert_eq!(value, want);
                w.shot(&mut gpu, &format!("lines-{word}-{}", lines.word()), lang);
                if lines == AnnouncerLines::None {
                    // The voice's own row, its description saying it is
                    // silent.
                    to_row(&mut gpu, &mut w, "announcer");
                    w.shot(&mut gpu, &format!("lines-{word}-none-voice"), lang);
                }
                if lines == AnnouncerLines::Normal {
                    w.key(&mut gpu, "Enter", "Enter");
                    w.until(&mut gpu, "the chooser", |env| {
                        env.state.borrow().chooser.is_some()
                    });
                    w.open_drawn(&mut gpu);
                    let tiles = w.env.state.borrow().chooser.as_ref().unwrap().tiles.clone();
                    assert_eq!(tiles.len(), 4, "{tiles:?}");
                    w.shot(&mut gpu, &format!("lines-{word}-chooser"), lang);
                    close(&mut gpu, &mut w);
                }
            }
        }
    }
    let _ = ddi_l10n::set_language("en");
}
