//! What the web tells Settings' Diagnostics (`ddi_platform::diagnostics`):
//! the build, the system's family and the browser from the User-Agent
//! (never the string itself), the graphics backend, and the sound output
//! and the refresh rate as the last play on this page measured them (a
//! page opens no sound of its own to ask). Never a name, a path or an id.

use std::cell::RefCell;

use ddi_platform::diagnostics::{AudioFacts, Facts, Graphics, Shell};

thread_local! {
    /// The sound output's settings and the display's refresh rate (Hz),
    /// as a play on this page last saw them.
    static SEEN: RefCell<(AudioFacts, Option<f64>)> = RefCell::default();
}

/// A play's sound output, once its context runs.
pub(crate) fn note_audio(audio: AudioFacts) {
    SEEN.with_borrow_mut(|s| s.0 = audio);
}

/// A play's display's refresh rate as it measured it (snapped to a
/// panel's rate).
pub(crate) fn note_refresh(hz: f64) {
    if hz.is_finite() && hz > 0.0 {
        SEEN.with_borrow_mut(|s| s.1 = Some(hz));
    }
}

/// The facts now.
pub(crate) fn facts() -> Facts {
    let navigator = web_sys::window().map(|w| w.navigator());
    let agent = navigator
        .as_ref()
        .and_then(|n| n.user_agent().ok())
        .unwrap_or_default();
    let touch = navigator
        .as_ref()
        .map_or(0, |n| n.max_touch_points().max(0) as u32);
    let graphics = match crate::web::screen::gpu_word() {
        "webgpu" => Some(Graphics::WebGpu),
        "webgl2" => Some(Graphics::WebGl2),
        _ => None,
    };
    let (audio, refresh_hz) = SEEN.with_borrow(Clone::clone);
    Facts {
        shell: Shell::Web,
        version: env!("CARGO_PKG_VERSION").into(),
        profile: None,
        system: ddi_platform::diagnostics::web_system(&agent, touch).map(String::from),
        architecture: None,
        browser: ddi_platform::diagnostics::web_browser(&agent),
        graphics,
        audio,
        refresh_hz,
    }
}
