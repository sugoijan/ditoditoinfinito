//! What the system itself says of the window, where winit's own notion
//! can be out of step with it (round WN2, `window_state::restore`).
//!
//! On macOS winit 0.30 records a fullscreen request before AppKit takes
//! it (`set_fullscreen` replaces its state, then calls
//! `toggleFullScreen:`): a request AppKit refuses without starting a
//! transition leaves `Window::fullscreen` saying fullscreen on a window
//! that is not, and asking winit again for the same is then nothing
//! (`fullscreen == old_fullscreen` returns). So the window's own style
//! mask says whether it is fullscreen, `isOnActiveSpace` whether its
//! Space shows, and a request made again where winit is out of step is
//! AppKit's `toggleFullScreen:` itself, which winit follows from its
//! delegate (`windowWillEnterFullScreen:` keeps its state, or sets it to
//! the window's display where it had none). Elsewhere winit's own state
//! is the window's (Windows and X11 set it as they are asked).

use winit::window::Window;

/// Whether the window is fullscreen, as the system says.
pub fn is_fullscreen(window: &Window) -> bool {
    #[cfg(target_os = "macos")]
    if let Some(w) = imp::ns_window(window) {
        return w
            .styleMask()
            .contains(objc2_app_kit::NSWindowStyleMask::FullScreen);
    }
    window.fullscreen().is_some()
}

/// Whether the window's Space is the one shown (macOS; true elsewhere).
pub fn on_active_space(window: &Window) -> bool {
    #[cfg(target_os = "macos")]
    if let Some(w) = imp::ns_window(window) {
        return w.isOnActiveSpace();
    }
    let _ = window;
    true
}

/// How a request for fullscreen was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    /// Through winit, on the display given.
    Winit,
    /// AppKit's `toggleFullScreen:` itself, winit's state saying
    /// fullscreen already (macOS).
    Toggle,
}

/// Asks the window, not fullscreen as the system says, for fullscreen on
/// `on` (its own display where none): through winit where winit agrees
/// it is not, else (macOS, winit out of step) by AppKit's own toggle.
pub fn enter_fullscreen(window: &Window, on: Option<winit::monitor::MonitorHandle>) -> Asked {
    #[cfg(target_os = "macos")]
    if window.fullscreen().is_some()
        && let Some(w) = imp::ns_window(window)
    {
        w.toggleFullScreen(None);
        return Asked::Toggle;
    }
    window.set_fullscreen(Some(winit::window::Fullscreen::Borderless(on)));
    Asked::Winit
}

/// The window's ground before its first frame is shown, the theme's
/// `Ground` (`rgb`, encoded sRGB), rather than the system's window color
/// (macOS: the window's background color, under the layer drawn into;
/// elsewhere winit offers none). With `animate` false, macOS opens it
/// without its zoom (the window's animation behavior None): it shows,
/// and can be drawn into, once it is on the screen.
pub fn ground(window: &Window, rgb: [f32; 3], animate: bool) {
    #[cfg(target_os = "macos")]
    if let Some(w) = imp::ns_window(window) {
        let [r, g, b] = rgb.map(f64::from);
        let color = objc2_app_kit::NSColor::colorWithSRGBRed_green_blue_alpha(r, g, b, 1.0);
        w.setBackgroundColor(Some(&color));
        if !animate {
            w.setAnimationBehavior(objc2_app_kit::NSWindowAnimationBehavior::None);
        }
    }
    let _ = (window, rgb, animate);
}

/// The window's state as the system has it, for the timeline when the
/// window was not reported shown (macOS: visible, occlusion, key, the
/// app active, the window's level, on the active Space).
pub fn state(window: &Window) -> String {
    #[cfg(target_os = "macos")]
    if let Some(w) = imp::ns_window(window) {
        let active = objc2::MainThreadMarker::new()
            .map(|m| objc2_app_kit::NSApplication::sharedApplication(m).isActive());
        return format!(
            "visible {}, occlusion visible {}, key {}, app active {:?}, level {}, on the active Space {}",
            w.isVisible(),
            w.occlusionState()
                .contains(objc2_app_kit::NSWindowOcclusionState::Visible),
            w.isKeyWindow(),
            active,
            w.level(),
            w.isOnActiveSpace(),
        );
    }
    format!(
        "visible {:?}, focused {}",
        window.is_visible(),
        window.has_focus()
    )
}

/// Typing into a field of ours starts: the system's text input is the
/// window's again (macOS: its input context activated, which
/// [`quiet_text_input`] had put to rest), the input method allowed and
/// its place the field's `caret`, a rectangle in logical pixels.
pub fn begin_text_input(window: &Window, caret: [f32; 4]) {
    #[cfg(target_os = "macos")]
    if let Some(context) = imp::input_context(window) {
        context.activate();
    }
    window.set_ime_allowed(true);
    text_input_area(window, caret);
}

/// Where the field's caret is, for the input method's own windows.
pub fn text_input_area(window: &Window, [x, y, w, h]: [f32; 4]) {
    use winit::dpi::{LogicalPosition, LogicalSize};
    window.set_ime_cursor_area(LogicalPosition::new(x, y), LogicalSize::new(w.max(1.0), h));
}

/// Typing ends: the input method is not allowed, and on macOS the caret
/// the system remembers is put far outside every display. winit's view
/// answers the system's question of where the caret is with the last
/// place it was told, typing or not, so whatever the system shows at
/// the caret (the input source's indicator, a blue plate with a letter)
/// would otherwise show where a field's caret last was, over a play
/// too. [`quiet_text_input`] is what keeps the system from asking.
pub fn end_text_input(window: &Window) {
    window.set_ime_allowed(false);
    #[cfg(target_os = "macos")]
    {
        use winit::dpi::{LogicalPosition, LogicalSize};
        window.set_ime_cursor_area(
            LogicalPosition::new(-20_000.0, -20_000.0),
            LogicalSize::new(0.0, 0.0),
        );
    }
}

/// While no field of ours is typed into, the window takes no text as
/// far as the system goes: on macOS the view's input context, where it
/// is the active one, is deactivated, and whether it was. AppKit
/// activates it whenever the window becomes the key window (winit's
/// view is always a text input client, since 0.30 has no way to say it
/// is not; `set_ime_allowed(false)` only stops winit from handing keys
/// to it), and an active one is shown the system's text hints at its
/// caret, the input source's indicator among them, with no field in
/// focus. Keys reach the window either way: an inactive context only
/// means no input method and no hints. Nothing elsewhere.
pub fn quiet_text_input(window: &Window) -> bool {
    #[cfg(target_os = "macos")]
    if let Some(context) = imp::input_context(window)
        && imp::is_current(&context)
    {
        context.deactivate();
        return true;
    }
    let _ = window;
    false
}

#[cfg(target_os = "macos")]
mod imp {
    use objc2::rc::Retained;
    use objc2_app_kit::{NSTextInputContext, NSView, NSWindow};
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use winit::window::Window;

    /// The window's view, as winit made it.
    fn ns_view(window: &Window) -> Option<&NSView> {
        let handle = window.window_handle().ok()?;
        let RawWindowHandle::AppKit(h) = handle.as_raw() else {
            return None;
        };
        // SAFETY: winit's pointer to the window's view, which lives as
        // long as the window; read on the main thread (the loop's).
        Some(unsafe { h.ns_view.cast().as_ref() })
    }

    /// The window's `NSWindow`, through its view.
    pub fn ns_window(window: &Window) -> Option<Retained<NSWindow>> {
        ns_view(window)?.window()
    }

    /// The view's text input context (it has one: winit's view is a
    /// text input client).
    pub fn input_context(window: &Window) -> Option<Retained<NSTextInputContext>> {
        ns_view(window)?.inputContext()
    }

    /// Whether `context` is the one the system has active now.
    pub fn is_current(context: &NSTextInputContext) -> bool {
        objc2::MainThreadMarker::new()
            .and_then(NSTextInputContext::currentInputContext)
            .is_some_and(|current| std::ptr::eq(&*current, context))
    }
}
