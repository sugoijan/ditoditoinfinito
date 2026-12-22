//! Settings → General → Troubleshooting's Diagnostics as the desktop
//! window draws it, offscreen on this machine's GPU, in English and
//! Japanese: the row opened, its preview, Copy pressed. What Copy asks to
//! copy is the English text, the same in both languages, and names no
//! one: not the home folder, not the user. Skipped where there is no GPU
//! adapter (CI). `DDI_OFFSCREEN_PPM=<dir>` keeps the pictures
//! (`diagnostics-<en|ja>-1280x720.png`), `DDI_DIAGNOSTICS_TEXT=<file>`
//! the text copied.

mod common;

use common::settings::{FORMAT, Window};
use ddi_desktop::gpu::{self, Gpu};
use ddi_ui::event::{KeyEvent, UiEvent};
use ddi_ui::request::UiRequest;
use ddi_ui::screens::options_diagnostics::{DIAGNOSTICS, DIAGNOSTICS_DIALOG};
use ddi_ui::state::settings::Level;

/// A key's press and release, every request they made.
fn press(w: &mut Window, code: &str) -> Vec<UiRequest> {
    let mut e = KeyEvent::down(code, code);
    let mut out = w.ui.handle(UiEvent::Key(e.clone())).requests;
    e.down = false;
    out.extend(w.ui.handle(UiEvent::Key(e)).requests);
    out
}

fn top(w: &Window) -> String {
    w.ui.layers()
        .into_iter()
        .rfind(|l| l.phase != "out")
        .map(|l| l.name.clone())
        .unwrap_or_default()
}

#[test]
fn diagnostics_shown_then_copied() {
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    // As the window's device would say it.
    ddi_desktop::diagnostics::set_graphics(adapter.get_info().backend);
    let (device, queue) = gpu::device(&adapter).unwrap();
    let mut gpu = Gpu::new(device, queue, FORMAT);
    let mut copies = Vec::new();
    for lang in ["en", "ja"] {
        assert!(ddi_l10n::set_language(lang));
        common::settings::store(Level::Advanced, lang, |_| {});
        let mut w = common::settings::settings_window(&mut gpu, [1280, 720], 1.0, |_| {});
        common::settings::open_section(&mut gpu, &mut w, "General");
        if w.ui.focused() != Some("RowsClip") {
            w.key(&mut gpu, "ArrowDown", "ArrowDown");
        }
        for _ in 0..80 {
            if w.env.state.borrow().option_id == DIAGNOSTICS {
                break;
            }
            w.key(&mut gpu, "ArrowRight", "ArrowRight");
        }
        assert_eq!(w.env.state.borrow().option_id, DIAGNOSTICS);
        assert!(
            press(&mut w, "Enter")
                .iter()
                .all(|r| !matches!(r, UiRequest::CopyText(..)))
        );
        w.until(&mut gpu, "the dialog", |env| {
            !env.state.borrow().details.is_empty()
        });
        assert_eq!(top(&w), DIAGNOSTICS_DIALOG);
        w.shot(&mut gpu, "diagnostics", lang);
        // Close focused first; Copy beside it.
        assert_eq!(w.ui.focused(), Some("Close"));
        press(&mut w, "ArrowRight");
        assert_eq!(w.ui.focused(), Some("Copy"));
        let asked: Vec<String> = press(&mut w, "Enter")
            .into_iter()
            .filter_map(|r| match r {
                UiRequest::CopyText(t, _) => Some(t),
                _ => None,
            })
            .collect();
        assert_eq!(asked.len(), 1, "one copy, on Copy");
        assert_eq!(asked[0], w.env.state.borrow().details_copy);
        w.frames(&mut gpu, 10);
        w.shot(&mut gpu, "diagnostics-copied", lang);
        assert_eq!(top(&w), DIAGNOSTICS_DIALOG, "the preview stays");
        copies.push(asked[0].clone());
    }
    let _ = ddi_l10n::set_language("en");
    assert_eq!(
        copies[0], copies[1],
        "copied in English whatever the language"
    );
    let text = &copies[0];
    assert!(
        text.starts_with(&format!(
            "Version: {}\nBuild: desktop\n",
            env!("CARGO_PKG_VERSION")
        )),
        "{text}"
    );
    #[cfg(target_os = "macos")]
    assert!(text.contains("\nSystem: macOS"), "{text}");
    // No one's name, no folder: the home folder and the user's name as
    // this machine has them appear nowhere in it.
    for var in ["HOME", "USER", "LOGNAME"] {
        if let Some(v) = std::env::var_os(var).map(|v| v.to_string_lossy().into_owned())
            && v.len() > 2
        {
            assert!(!text.contains(&v), "{var} in the copy");
        }
    }
    assert!(
        !text.contains("/Users/") && !text.contains("/home/") && !text.contains(":\\"),
        "{text}"
    );
    if let Some(file) = std::env::var_os("DDI_DIAGNOSTICS_TEXT") {
        std::fs::write(file, text).expect("the text copied");
    }
}
