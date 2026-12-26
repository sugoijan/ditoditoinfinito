//! The title menu (`ScreenTitleMenu` in the theme compatibility model).
//! Choice IDs and capabilities belong to the host; actors belong to the look.
use std::rc::Rc;

use super::{Env, ground};
use crate::look::{Spec, call};
use crate::nav::{Focusable, MenuAction};
use crate::screen::{Cx, Handled, Input, Screen};
use ddi_actor::{Actor, Kind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Singleplayer,
    /// The multiplayer home (behind no switch since 2026-11-14).
    Multiplayer,
    Options,
    Credits,
    Quit,
}

impl Choice {
    pub fn id(self) -> &'static str {
        match self {
            Self::Singleplayer => "Singleplayer",
            Self::Multiplayer => "Multiplayer",
            Self::Options => "Options",
            Self::Credits => "Credits",
            Self::Quit => "Quit",
        }
    }
}

pub type Action = Rc<dyn Fn(Choice, &mut Cx)>;

pub struct StartScreen {
    env: Env,
    desktop: bool,
    action: Action,
    size: [f32; 2],
    zoom: f32,
    initial_focus: Option<String>,
    live: super::Live,
    rain: super::MenuRain,
    /// The title stands in place on the first entrance ([`Self::in_place`]).
    in_place: bool,
    /// The title stayed where it is as the screen left for the credits,
    /// whose roll begins with it there (round CR1b): its exit is put back
    /// once the screen is current again.
    title_kept: bool,
    /// Where the first choice lands, for a shell's loader bar
    /// ([`Screen::loader_place`]).
    first_choice: Option<[f32; 3]>,
    /// What the debug state was last told: the hints' keys (`None`: the
    /// keyboard's) and the compact layout.
    published: Option<(Option<[String; 2]>, bool)>,
}

/// Where the start menu's parts are, in its own units ([`layout`]).
struct Layout {
    size: [f32; 2],
    zoom: f32,
    /// The choices' width, their rows' height and the gap between them.
    width: f32,
    row: f32,
    gap: f32,
    title_height: f32,
    /// The title's top.
    top: f32,
}

/// The start menu laid out on `viewport` with `choices` choices.
fn layout(env: &Env, viewport: &ddi_actor::screen::Viewport, choices: usize) -> Layout {
    let (size, zoom) = super::narrow_fit(env, viewport.screen);
    let [w, h] = size;
    let width = env.metric("TitleMenu.Width", 380.0).min(w - 32.0);
    let css_scale = viewport.scale / viewport.ratio * zoom;
    let row = env
        .metric("TitleMenu.RowHeight", 52.0)
        .max(44.0 / css_scale);
    let gap = env.metric("TitleMenu.Gap", 12.0);
    let menu_height = choices as f32 * (row + gap) - gap;
    let title_height = env
        .metric("TitleMenu.TitleHeight", 48.0)
        .min((h - menu_height - 36.0).max(24.0));
    let total = menu_height + title_height + 20.0;
    let top = ((h - total) / 2.0).max(8.0);
    Layout {
        size,
        zoom,
        width,
        row,
        gap,
        title_height,
        top,
    }
}

thread_local! {
    /// How many choices the start menu last laid out (its title's place
    /// depends on it): Quit or not.
    static CHOICES: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

/// The title's width on a menu `width` wide, in the menu's own units: the
/// side its image is asked for at, by every screen that shows the title,
/// so that they draw one copy of it. Without the menu's zoom: on an
/// upright phone or tablet, where that is over 1, the copy has less than a
/// texel for each pixel, by choice: the next one up takes four times its
/// memory.
pub(super) fn title_width(env: &Env, width: f32) -> f32 {
    env.metric("TitleMenu.TitleWidth", 520.0).min(width - 32.0)
}

/// Where the start menu draws its title on `viewport`, as the screen
/// sees it (its middle and its size, the menu's zoom applied): the
/// credits' roll begins with the title exactly there (round CR1b). The
/// menu's choices as it last had them; before it was ever shown, the
/// desktop's five (with Quit), the web's four.
pub fn title_place(env: &Env, viewport: &ddi_actor::screen::Viewport) -> ([f32; 2], [f32; 2]) {
    let choices = CHOICES
        .get()
        .unwrap_or(if env.platform == super::data::Platform::Desktop {
            5
        } else {
            4
        });
    let l = layout(env, viewport, choices);
    let [w, _] = l.size;
    let tw = title_width(env, w);
    (
        [w / 2.0 * l.zoom, (l.top + l.title_height / 2.0) * l.zoom],
        [tw * l.zoom, l.title_height * l.zoom],
    )
}

impl StartScreen {
    pub fn new(env: Env, desktop: bool, action: Action) -> Self {
        Self {
            env,
            desktop,
            action,
            size: [0.0; 2],
            zoom: 1.0,
            initial_focus: None,
            live: Default::default(),
            rain: Default::default(),
            in_place: false,
            title_kept: false,
            first_choice: None,
            published: None,
        }
    }

    pub fn with_focus(mut self, focus: Option<String>) -> Self {
        self.initial_focus = focus;
        self
    }

    /// `yes`: the screen comes up under a loader (the web page's, which
    /// shows the title where this screen's lands; desktop's, which is
    /// this screen with its choices held), so the title stands
    /// in place from the first frame rather than sliding in from the
    /// top; its entrance is kept for the next times (the screen coming
    /// back from another). The choices still come in from below.
    pub fn in_place(mut self, yes: bool) -> Self {
        self.in_place = yes;
        self
    }

    fn choices(&self) -> Vec<Choice> {
        let mut choices = vec![
            Choice::Singleplayer,
            Choice::Multiplayer,
            Choice::Options,
            Choice::Credits,
        ];
        if self.desktop {
            choices.push(Choice::Quit);
        }
        choices
    }

    fn tree(&mut self, cx: &mut Cx) -> Actor {
        let Layout {
            size,
            zoom,
            width,
            row,
            gap,
            title_height,
            top,
        } = layout(&self.env, cx.viewport(), self.choices().len());
        CHOICES.set(Some(self.choices().len()));
        self.size = size;
        self.zoom = zoom;
        let [w, _] = size;
        let env = &self.env;
        use ddi_l10n::msg::start;
        let mut entries = vec![
            ("Singleplayer", start::singleplayer(), "TitleMenu.Primary"),
            ("Multiplayer", start::multiplayer_open(), "TitleMenu.Choice"),
            ("Options", start::options(), "TitleMenu.Choice"),
            ("Credits", start::credits(), "TitleMenu.Choice"),
        ];
        if self.desktop {
            entries.push(("Quit", start::quit(), "TitleMenu.Choice"));
        }
        let header = title_height + 20.0;
        let mut children = vec![ground(env, size)];
        if let Some(background) = self.rain.actor(env, cx, size, zoom) {
            children.push(background);
        }
        let spec = Spec::new(
            [
                title_width(env, w),
                title_height,
            ],
            ddi_l10n::msg::common::game_name(),
        );
        let mut title = env
            .look
            .component("TitleMenu.Title", &spec)
            .unwrap_or_else(|| {
                env.text(
                    "Title",
                    &spec.text,
                    env.metric("TitleMenu.TitleSize", 30.0),
                    700,
                    "Text",
                )
            });
        if let Some(source) = env.look.image("TitleMenu.Title") {
            let texture = cx.atlas_texture(source, spec.size[0]);
            super::sprites_mut(&mut title, &mut |s| s.texture = texture);
        }
        call(&mut title, "xy", &[w / 2.0, top + title_height / 2.0]);
        children.push(title);
        self.first_choice = Some([
            w / 2.0 * zoom,
            (top + header + row / 2.0) * zoom,
            width * zoom,
        ]);
        let mut choices = Vec::new();
        for (i, (id, label, component)) in entries.iter().enumerate() {
            choices.push(env.component(
                component,
                "Button",
                &Spec::new([width, row], label.as_str()),
                id,
                [w / 2.0, top + header + row / 2.0 + i as f32 * (row + gap)],
            ));
        }
        let mut choices = Actor::new(Kind::Frame(choices));
        choices.name = "MenuChoices".into();
        children.push(choices);
        let mut root = Actor::new(Kind::Frame(children));
        call(&mut root, "zoom", &[zoom]);
        // The title from above (as the screens' header), the choices from
        // below (as their footer).
        super::transitions(
            &mut root,
            env,
            &[
                ("Title", super::Edge::Top),
                ("MenuChoices", super::Edge::Bottom),
            ],
        );
        if self.in_place
            && let Some(title) = root.children_mut().iter_mut().find(|c| c.name == "Title")
        {
            // No entrance this once: `update` puts the real one back.
            crate::look::command_of(title, "On", "");
        }
        self.publish(cx.hints());
        root
    }

    /// Tells the debug state this screen's, each frame (a screen above may
    /// have told its own meanwhile), worded only when it changed.
    fn publish(&mut self, hints: &crate::controller_hints::Hints) {
        use ddi_l10n::msg::common as msg;
        let label = |caps: Vec<crate::keycaps::Keycap>| {
            caps.iter()
                .map(crate::keycaps::Keycap::label)
                .collect::<Vec<_>>()
                .join(" ")
        };
        let keys = hints.active().then(|| {
            [
                label(hints.actions(&[ddi_engine::MenuInput::Up, ddi_engine::MenuInput::Down])),
                label(hints.activate()),
            ]
        });
        let compact = self.size[0] < super::DESIGN[0] || self.size[1] < 480.0;
        let mut st = self.env.state.borrow_mut();
        let key = (keys, compact);
        if st.screen == "start" && self.published.as_ref() == Some(&key) {
            return;
        }
        st.screen = "start".into();
        st.compact = compact;
        st.backdrop = None;
        st.hints = match &key.0 {
            Some([moves, choose]) => vec![
                msg::hint_move(moves.as_str()).into(),
                msg::hint_choose(choose.as_str()).into(),
            ],
            None => vec![
                msg::hint_move("↑↓").into(),
                msg::hint_choose("ENTER").into(),
            ],
        };
        st.page_items = self.focusables().into_iter().map(|f| f.name).collect();
        drop(st);
        self.published = Some(key);
    }
}

impl Screen for StartScreen {
    fn defer_initial_focus(&self) -> bool {
        true
    }

    /// A shell's loader bar where the first choice lands (the web's
    /// loader draws its own there, `site/boot.js`).
    fn loader_place(&self) -> Option<[f32; 3]> {
        self.first_choice
    }

    /// Its Settings choice.
    fn settings_target(&self) -> Option<String> {
        Some(Choice::Options.id().to_string())
    }

    fn presentation(&self) -> Option<crate::look::Presentation<'_>> {
        Some(self.env.presentation())
    }

    fn name(&self) -> &str {
        "start"
    }
    fn build(&mut self, cx: &mut Cx) -> Actor {
        let root = self.tree(cx);
        if let Some(f) = self
            .initial_focus
            .take()
            .filter(|f| self.focusables().iter().any(|c| &c.name == f))
        {
            cx.focus(f);
        }
        root
    }
    fn message(&mut self, m: &crate::Message, _root: &mut Actor, cx: &mut Cx) {
        if m.name == crate::controller_hints::CHANGED {
            self.publish(cx.hints());
        }
    }
    fn focusables(&self) -> Vec<Focusable> {
        self.choices()
            .iter()
            .map(|c| Focusable::new(c.id()))
            .collect()
    }
    fn update(&mut self, _dt: f32, root: &mut Actor, cx: &mut Cx) {
        if !cx.is_current_screen() {
            return;
        }
        if std::mem::take(&mut self.title_kept) {
            // Back from the credits: the title's exit as it was.
            super::transitions(root, &self.env, &[("Title", super::Edge::Top)]);
        }
        if self.in_place && !cx.holding() {
            // The first `On` was played at the push: the title's entrance
            // is back for the next (the screen uncovered again; under the
            // web's loader, once it has faded).
            self.in_place = false;
            super::transitions(root, &self.env, &[("Title", super::Edge::Top)]);
        }
        let (size, zoom) = super::narrow_fit(&self.env, cx.viewport().screen);
        if self.size != size || self.zoom != zoom {
            let left = root.tween_time_left();
            *root = self.tree(cx);
            if let Some(actor) = cx
                .focused()
                .and_then(|name| crate::hit::find_mut(root, name))
            {
                crate::widgets::play(actor, "GainFocus");
            }
            super::relaid(root, left, cx);
        }
        self.rain.tick(&self.env, cx, root, self.size);
        self.live.tick(root, "Title", &self.env, cx);
        self.publish(cx.hints());
    }
    fn animating(&self) -> bool {
        self.live.animating(&self.env) || self.rain.animating(&self.env)
    }
    fn input(&mut self, input: &Input, root: &mut Actor, cx: &mut Cx) -> Handled {
        match input {
            Input::Hover {
                target: Some(target),
            } => {
                if let Some(button) = self
                    .focusables()
                    .into_iter()
                    .find(|b| target.within(&b.name))
                {
                    cx.focus(button.name);
                }
                Handled::Yes
            }
            // Back goes to Quit where there is one, and no further: the
            // menu is the first screen.
            Input::Menu {
                action: MenuAction::Back,
                ..
            } => {
                if self.desktop {
                    cx.focus(Choice::Quit.id());
                }
                Handled::Yes
            }
            Input::Activate { name } => {
                if let Some(choice) = self.choices().into_iter().find(|c| c.id() == name) {
                    if choice == Choice::Credits
                        && let Some(title) =
                            root.children_mut().iter_mut().find(|c| c.name == "Title")
                    {
                        // Only the choices leave: the credits' roll begins
                        // with the title where it is, the rain going on.
                        crate::look::command_of(title, "Off", "");
                        crate::look::command_of(title, "Cancel", "");
                        self.title_kept = true;
                    }
                    (self.action)(choice, cx);
                }
                Handled::Yes
            }
            _ => Handled::No,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screens::test_kit::env;
    use crate::testing::Harness;
    use crate::{PointerKind, TextMode, UiRequest};
    use std::cell::RefCell;

    #[test]
    fn first_key_only_focuses_singleplayer_and_hover_moves_focus() {
        for (code, key) in [
            ("Enter", "Enter"),
            ("Space", " "),
            ("Escape", "Escape"),
            ("ArrowDown", "ArrowDown"),
            ("a", "a"),
            ("ShiftLeft", "Shift"),
            ("F2", "F2"),
        ] {
            let calls = Rc::new(RefCell::new(Vec::new()));
            let sink = calls.clone();
            let mut h = Harness::new(super::super::DESIGN, [1280.0, 720.0], 1.0, TextMode::Own);
            h.push(StartScreen::new(
                env(),
                true,
                Rc::new(move |c, _| sink.borrow_mut().push(c)),
            ));
            h.run(0.3);
            assert_eq!(h.ui.focused(), None);
            h.key(code, key);
            assert_eq!(h.ui.focused(), Some("Singleplayer"), "{code}");
            assert!(
                calls.borrow().is_empty(),
                "the wake-up key must not activate: {code}"
            );
            h.hover(h.centre("Options"));
            assert_eq!(h.ui.focused(), Some("Options"));
            h.hover(h.centre("Credits"));
            assert_eq!(h.ui.focused(), Some("Credits"));
            assert!(calls.borrow().is_empty(), "hover never activates");
        }
    }

    #[test]
    fn deferred_focus_does_not_add_an_extra_click_or_lose_explicit_restoration() {
        let calls = Rc::new(RefCell::new(Vec::new()));
        let sink = calls.clone();
        let mut h = Harness::new(super::super::DESIGN, [1280.0, 720.0], 1.0, TextMode::Own);
        h.push(StartScreen::new(
            env(),
            false,
            Rc::new(move |c, _| sink.borrow_mut().push(c)),
        ));
        h.run(0.3);
        h.tap(PointerKind::Touch, "Credits");
        assert_eq!(*calls.borrow(), [Choice::Credits]);
        let mut h = Harness::new(super::super::DESIGN, [1280.0, 720.0], 1.0, TextMode::Own);
        h.push(
            StartScreen::new(env(), false, Rc::new(|_, _| {})).with_focus(Some("Options".into())),
        );
        h.run(0.3);
        assert_eq!(h.ui.focused(), Some("Options"));
    }

    #[test]
    fn title_choices_focus_and_activate_and_put_quit_last() {
        for desktop in [false, true] {
            let calls = Rc::new(RefCell::new(Vec::new()));
            let sink = calls.clone();
            let mut h = Harness::new(super::super::DESIGN, [1280.0, 720.0], 1.0, TextMode::Own);
            h.push(StartScreen::new(
                env(),
                desktop,
                Rc::new(move |choice, _| sink.borrow_mut().push(choice)),
            ));
            h.run(0.3);
            assert_eq!(h.ui.focused(), None);
            h.key("a", "a");
            assert_eq!(h.ui.focused(), Some("Singleplayer"));
            // Back goes to Quit on desktop (again and again: no further),
            // and does nothing where there is no Quit.
            for key in ["Escape", "Backspace", "Escape"] {
                h.key(key, key);
                assert_eq!(
                    h.ui.focused(),
                    Some(if desktop { "Quit" } else { "Singleplayer" })
                );
            }
            h.pad(MenuAction::Back, true);
            h.pad(MenuAction::Back, false);
            assert_eq!(h.ui.layers().len(), 1);
            assert!(calls.borrow().is_empty());
            assert!(!h.requests.contains(&UiRequest::Quit));
            if desktop {
                h.key("ArrowUp", "ArrowUp");
                assert_eq!(h.ui.focused(), Some("Credits"));
                for _ in 0..3 {
                    h.key("ArrowUp", "ArrowUp");
                }
            }
            assert_eq!(h.ui.focused(), Some("Singleplayer"));
            h.key("ArrowDown", "ArrowDown");
            assert_eq!(h.ui.focused(), Some("Multiplayer"));
            h.key("Enter", "Enter");
            h.pad(MenuAction::Start, true);
            h.pad(MenuAction::Start, false);
            h.tap(PointerKind::Mouse, "Multiplayer");
            h.tap(PointerKind::Touch, "Multiplayer");
            {
                let calls = calls.borrow();
                assert!(!calls.is_empty(), "Multiplayer opens its home");
                assert!(calls.iter().all(|c| *c == Choice::Multiplayer), "{calls:?}");
            }
            calls.borrow_mut().clear();
            // The number pad's 2 is Down (its key "2" with Num Lock on).
            h.key("Numpad2", "2");
            assert_eq!(h.ui.focused(), Some("Options"));
            h.key("NumpadEnter", "Enter");
            assert_eq!(*calls.borrow(), [Choice::Options]);
            assert_eq!(h.texts().iter().any(|s| s == "Quit"), desktop);
            h.pad(MenuAction::Down, true);
            h.pad(MenuAction::Down, false);
            assert_eq!(h.ui.focused(), Some("Credits"));
            if desktop {
                h.pad(MenuAction::Down, true);
                h.pad(MenuAction::Down, false);
                assert_eq!(h.ui.focused(), Some("Quit"));
                assert!(h.centre("Quit")[1] > h.centre("Credits")[1]);
            }
        }
    }

    #[test]
    fn title_choices_fit_and_keep_touch_targets_after_resizing() {
        for desktop in [false, true] {
            let mut h = Harness::new(super::super::DESIGN, [1280.0, 720.0], 1.0, TextMode::Own);
            h.push(StartScreen::new(env(), desktop, Rc::new(|_, _| {})));
            h.run(0.3);
            h.key("a", "a");
            h.pad(MenuAction::Down, true);
            h.pad(MenuAction::Down, false);
            assert_eq!(h.ui.focused(), Some("Multiplayer"));
            for size in [
                [1280.0, 720.0],
                [390.0, 844.0],
                [844.0, 390.0],
                [320.0, 568.0],
            ] {
                h.send(crate::UiEvent::Resize { size, ratio: 1.0 });
                h.run(0.3);
                assert_eq!(h.ui.focused(), Some("Multiplayer"));
                for name in ["Singleplayer", "Multiplayer", "Options", "Credits", "Quit"] {
                    if name == "Quit" && !desktop {
                        continue;
                    }
                    let [x0, y0, x1, y1] = h.ui.bounds(name).unwrap();
                    let [x0, y0] = h.css([x0, y0]);
                    let [x1, y1] = h.css([x1, y1]);
                    assert!(
                        x0 >= 0.0 && y0 >= 0.0 && x1 <= size[0] && y1 <= size[1],
                        "{name} {size:?}"
                    );
                    assert!(y1 - y0 >= 43.99, "{name} height {}", y1 - y0);
                }
            }
        }
    }

    #[test]
    fn singleplayer_does_not_pass_start_through_and_back_returns_once() {
        let env = env();
        let mut h = Harness::new(super::super::DESIGN, [1280.0, 720.0], 1.0, TextMode::Own);
        h.push(super::super::sample::start_screen(&env, true));
        h.run(0.3);
        h.key("Enter", "Enter");
        assert_eq!(h.ui.layers().last().unwrap().name, "start");
        h.key_down("Enter", "Enter");
        h.run(0.5);
        assert_eq!(h.ui.layers().last().unwrap().name, "select");
        h.key_up("Enter", "Enter");
        let song = env.state.borrow().song.clone();
        h.key_down("Backspace", "Backspace");
        h.run(0.5);
        assert_eq!(h.ui.layers().last().unwrap().name, "start");
        assert_eq!(env.state.borrow().song, song);
        assert!(!h.requests.contains(&UiRequest::Quit));
        h.key_up("Backspace", "Backspace");
        assert_eq!(h.ui.focused(), Some("Singleplayer"));
    }

    #[test]
    fn the_title_stands_in_place_under_the_loader_and_slides_in_later() {
        let env = env();
        let mut h = Harness::new(super::super::DESIGN, [1280.0, 720.0], 1.0, TextMode::Own);
        h.push(super::super::sample::start_screen(&env, false).in_place(true));
        h.frame(0.01);
        let first = h.ui.bounds("Title").expect("the title");
        h.run(0.5);
        let rest = h.ui.bounds("Title").expect("the title");
        assert_eq!(first, rest, "the title moved in");
        // Options and back: the title comes in from the top as usual.
        h.key("a", "a");
        h.key("ArrowDown", "ArrowDown");
        h.key("ArrowDown", "ArrowDown");
        h.key("Enter", "Enter");
        h.run(0.5);
        assert_eq!(h.ui.layers().last().unwrap().name, "options");
        h.key("Escape", "Escape");
        let mut frames = 0;
        while h.ui.layers().last().unwrap().name != "start" {
            h.frame(0.01);
            frames += 1;
            assert!(frames < 100, "never back");
        }
        h.frame(0.01);
        let back = h.ui.bounds("Title").expect("the title");
        h.run(0.5);
        let settled = h.ui.bounds("Title").expect("the title");
        assert_eq!(settled, rest);
        assert!(back[1] < settled[1] - 10.0, "{back:?} {settled:?}");
    }

    #[test]
    fn held_entrances_come_in_at_the_reveal_with_the_title_in_place() {
        let env = env();
        let mut h = Harness::new(super::super::DESIGN, [1280.0, 720.0], 1.0, TextMode::Own);
        h.ui.hold_entrances(true);
        h.push(super::super::sample::start_screen(&env, false).in_place(true));
        h.run(0.5);
        // Unseen under the loader, the title standing where it will.
        assert_eq!(
            h.actor("MenuChoices").current().diffuse()[3],
            0.0,
            "the choices showed"
        );
        let title = h.ui.bounds("Title").expect("the title");
        let before = h.ui.bounds("MenuChoices").expect("the choices");
        h.ui.reveal();
        h.frame(0.01);
        let entering = h.ui.bounds("MenuChoices").expect("the choices");
        assert!(entering[1] > before[1] + 10.0, "{entering:?} {before:?}");
        h.run(0.5);
        assert_eq!(
            h.actor("MenuChoices").current().diffuse()[3],
            1.0,
            "the choices stayed hidden"
        );
        assert_eq!(h.ui.bounds("MenuChoices").expect("the choices"), before);
        assert_eq!(h.ui.bounds("Title").expect("the title"), title);
        // A later screen, and back: the usual entrances.
        h.key("a", "a");
        h.key("ArrowDown", "ArrowDown");
        h.key("ArrowDown", "ArrowDown");
        h.key("Enter", "Enter");
        h.run(0.5);
        assert_eq!(h.ui.layers().last().unwrap().name, "options");
        // Seen: nothing pushed after the reveal waits for another.
        assert!(!h.ui.holding(), "a screen after the reveal was held");
        assert_eq!(
            h.actor("Header").current().diffuse()[3],
            1.0,
            "the screen after the reveal stayed unseen"
        );
        h.key("Escape", "Escape");
        let mut frames = 0;
        while h.ui.layers().last().unwrap().name != "start" {
            h.frame(0.01);
            frames += 1;
            assert!(frames < 100, "never back");
        }
        h.frame(0.01);
        let back = h.ui.bounds("MenuChoices").expect("the choices");
        h.run(0.5);
        assert!(back[1] > before[1] + 10.0, "{back:?} {before:?}");
        assert_eq!(h.ui.bounds("MenuChoices").expect("the choices"), before);
    }

    #[test]
    fn options_returns_to_title_and_restores_focus() {
        let mut h = Harness::new(super::super::DESIGN, [1280.0, 720.0], 1.0, TextMode::Own);
        h.push(super::super::sample::start_screen(&env(), true));
        h.run(0.3);
        h.key("a", "a");
        h.key("ArrowDown", "ArrowDown");
        h.key("ArrowDown", "ArrowDown");
        h.key("Enter", "Enter");
        // The start menu leaves first, then Options comes in.
        h.run(0.5);
        assert_eq!(h.ui.layers().last().unwrap().name, "options");
        h.key("Escape", "Escape");
        h.run(0.3);
        assert_eq!(h.ui.layers().last().unwrap().name, "start");
        assert_eq!(h.ui.focused(), Some("Options"));
    }
}
