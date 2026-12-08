//! Settings as the desktop window draws it, offscreen on this machine's
//! GPU, for the Settings tests (`settings_offscreen`,
//! `settings_cards_offscreen`, `settings_dials_offscreen`,
//! `settings_explained_offscreen`, `settings_gallery`): the window's UI
//! and what it draws with ([`Window`]), Settings opened over the start
//! menu on its home ([`settings_window`]) or from a room on This room
//! ([`settings_window_in`]), and the presses and waits each of them makes
//! (a section opened, a row reached, a chooser closed, a section's pages
//! pictured). Every wait is for a state, never a time.

use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;

use ddi_desktop::gpu::Gpu;
use ddi_ui::event::{KeyEvent, Modifiers, TextEvent, UiEvent};
use ddi_ui::screens::Env;
use ddi_ui::state::settings::{Level, Settings};
use ddi_ui::{Ui, UiRequest};

pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// The window's UI and what it draws with, at a size.
pub struct Window {
    pub ui: Ui,
    pub env: Env,
    pub size: [u32; 2],
    /// The clip's frames, where kept, and how many so far.
    pub clip: Option<(PathBuf, usize)>,
    /// The longest frame since asked, and how many frames.
    pub longest: f64,
    pub frames: usize,
    /// Settings' shared state: the settings as edited (the Preview's
    /// layout among them, which is no stored setting), handed to the
    /// field preview each frame as the window's loop does, and the
    /// cards' stills asked of the GPU. None: the field preview on the
    /// stored settings and no still drawn (a window over another screen,
    /// and round ST1's pictures, from before the cards had stills).
    pub shared: Option<Rc<ddi_desktop::options::Shared>>,
    /// The frames a picture waits for every entrance to be over.
    pub settle: usize,
    /// Run before each frame (a room's clients ticked on a test's clock,
    /// as the window's loop ticks them); none for most tests.
    pub each_frame: Option<Box<dyn FnMut()>>,
    /// Frames drawn into this texture and not read back, where set
    /// ([`Window::unread`]: a long walk's frames between its pictures);
    /// [`Window::tick`] then gives no pixels, [`Window::read`] does.
    pub unread: Option<(wgpu::Texture, wgpu::TextureView)>,
}

impl Window {
    /// The window over `ui` (no Settings' shared state).
    pub fn new(ui: Ui, env: Env, size: [u32; 2]) -> Window {
        Window {
            ui,
            env,
            size,
            clip: None,
            longest: 0.0,
            frames: 0,
            shared: None,
            settle: 30,
            each_frame: None,
            unread: None,
        }
    }

    /// From now on frames are drawn and not read back (but by
    /// [`Window::read`]), much the faster at a large size.
    pub fn unread(&mut self, gpu: &Gpu) {
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("unread"),
            size: wgpu::Extent3d {
                width: self.size[0],
                height: self.size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.unread = Some((texture, view));
    }

    /// A frame, read back whatever [`Window::unread`] says.
    pub fn read(&mut self, gpu: &mut Gpu) -> Vec<u8> {
        let unread = self.unread.take();
        let pixels = self.tick(gpu);
        self.unread = unread;
        pixels
    }

    /// As the window does: the preview told where, on the settings as
    /// edited (the Preview's layout among them) when it shows.
    fn apply(
        shared: Option<&ddi_desktop::options::Shared>,
        gpu: &mut Gpu,
        requests: Vec<UiRequest>,
    ) {
        for r in requests {
            match r {
                UiRequest::FieldPreview(rect) => {
                    gpu.field.set_rect(rect);
                    if rect.is_some() {
                        match shared {
                            Some(s) => gpu.field.set_settings(&s.preview_settings()),
                            None => gpu.field.set_settings(&Settings::load()),
                        }
                    }
                }
                UiRequest::Stills(w) if shared.is_some() => gpu.want_stills(&w),
                _ => {}
            }
        }
    }

    /// A frame, a 60th of a second on: drawn, and kept in the clip.
    pub fn tick(&mut self, gpu: &mut Gpu) -> Vec<u8> {
        let t = Instant::now();
        if let Some(f) = &mut self.each_frame {
            f();
        }
        self.ui.update(1.0 / 60.0);
        let requests = self.ui.take_requests();
        Self::apply(self.shared.as_deref(), gpu, requests);
        if let Some(s) = self.shared.as_ref().and_then(|s| s.take_edited()) {
            gpu.field.set_settings(&s);
        }
        let pixels = match &self.unread {
            Some((_, view)) => {
                gpu.draw(&mut self.ui, view, self.size);
                Vec::new()
            }
            None => gpu.draw_offscreen(&mut self.ui, self.size, FORMAT),
        };
        self.longest = self.longest.max(t.elapsed().as_secs_f64());
        self.frames += 1;
        if let Some((dir, n)) = &mut self.clip {
            // 30 a second: every other frame.
            if *n % 2 == 0 {
                let path = dir.join(format!("{:05}.png", *n / 2));
                image::save_buffer(
                    path,
                    &pixels,
                    self.size[0],
                    self.size[1],
                    image::ColorType::Rgba8,
                )
                .expect("a clip's frame");
            }
            *n += 1;
        }
        pixels
    }

    pub fn frames(&mut self, gpu: &mut Gpu, n: usize) {
        for _ in 0..n {
            self.tick(gpu);
        }
    }

    pub fn key_with(&mut self, gpu: &mut Gpu, code: &str, key: &str, modifiers: Modifiers) {
        let mut e = KeyEvent::down(code, key);
        e.modifiers = modifiers;
        let out = self.ui.handle(UiEvent::Key(e.clone()));
        Self::apply(self.shared.as_deref(), gpu, out.requests);
        e.down = false;
        let out = self.ui.handle(UiEvent::Key(e));
        Self::apply(self.shared.as_deref(), gpu, out.requests);
    }

    pub fn key(&mut self, gpu: &mut Gpu, code: &str, key: &str) {
        self.key_with(gpu, code, key, Modifiers::default());
    }

    pub fn typed(&mut self, gpu: &mut Gpu, text: &str) {
        let out = self
            .ui
            .handle(UiEvent::Text(TextEvent::Commit(text.into())));
        Self::apply(self.shared.as_deref(), gpu, out.requests);
    }

    /// Frames until `done` holds, a bounded number: a state, never a time;
    /// whether it did.
    pub fn try_until(&mut self, gpu: &mut Gpu, done: impl Fn(&Window) -> bool) -> bool {
        for _ in 0..super::SKIN_FRAMES {
            if done(self) {
                return true;
            }
            self.tick(gpu);
        }
        done(self)
    }

    /// [`Window::try_until`], failing the test where it never holds.
    pub fn until(&mut self, gpu: &mut Gpu, what: &str, done: impl Fn(&Env) -> bool) {
        if self.try_until(gpu, |w| done(&w.env)) {
            return;
        }
        let st = self.env.state.borrow();
        panic!(
            "{what}: never ({:?} {:?} {:?} {:?})",
            st.options_view, st.dial, st.chooser, st.cards
        );
    }

    /// Frames until the section's cards have their stills: the section's
    /// own asked (as many as its cards' stills), and all in.
    pub fn stills_in(&mut self, gpu: &mut Gpu) {
        self.until(gpu, "the cards' stills", stills_are_in);
    }

    /// [`Window::stills_in`], not failing: whether they came.
    pub fn try_stills_in(&mut self, gpu: &mut Gpu) -> bool {
        self.try_until(gpu, |w| stills_are_in(&w.env))
    }

    /// The dial open drawn: its still in (and moving where it moves), or
    /// its drawing; the chooser open, every tile drawn.
    pub fn open_drawn(&mut self, gpu: &mut Gpu) {
        self.until(gpu, "the chooser drawn", open_is_drawn);
    }

    /// [`Window::open_drawn`], not failing: whether it was.
    pub fn try_open_drawn(&mut self, gpu: &mut Gpu) -> bool {
        self.try_until(gpu, |w| open_is_drawn(&w.env))
    }

    /// Every entrance over, then the frame kept as `<what>-<lang>-<w>x<h>.png`.
    pub fn shot(&mut self, gpu: &mut Gpu, what: &str, lang: &str) {
        self.frames(gpu, self.settle);
        let pixels = self.tick(gpu);
        let [w, h] = self.size;
        super::shot(&format!("{what}-{lang}-{w}x{h}.png"), &pixels, self.size);
    }

    /// The costs tables: the card focused opened (Enter), the time until
    /// it is drawn and its longest frame meanwhile, in seconds.
    pub fn opened(&mut self, gpu: &mut Gpu) -> (f64, f64) {
        self.longest = 0.0;
        let t = Instant::now();
        self.key(gpu, "Enter", "Enter");
        self.open_drawn(gpu);
        (t.elapsed().as_secs_f64(), self.longest)
    }

    /// The costs tables: a second of frames, their mean and 95th
    /// percentile in milliseconds.
    pub fn second_of_frames(&mut self, gpu: &mut Gpu) -> (f64, f64) {
        let mut times = Vec::new();
        for _ in 0..60 {
            let t = Instant::now();
            self.tick(gpu);
            times.push(t.elapsed().as_secs_f64() * 1000.0);
        }
        times.sort_by(f64::total_cmp);
        (
            times.iter().sum::<f64>() / times.len() as f64,
            times[times.len() * 95 / 100],
        )
    }
}

/// The section's cards have their stills ([`Window::stills_in`]).
fn stills_are_in(env: &Env) -> bool {
    env.state.borrow().cards.as_ref().is_none_or(|c| {
        let want = c.pictures.iter().filter(|p| *p == "still").count();
        c.stills == want && c.drawn == c.stills
    })
}

/// The dial or the chooser open is drawn ([`Window::open_drawn`]).
fn open_is_drawn(env: &Env) -> bool {
    let st = env.state.borrow();
    match (&st.dial, &st.chooser) {
        (Some(d), _) => d.drawn && (d.picture != "still" || d.live || env.reduced()),
        (None, Some(c)) => c.drawn == c.tiles.len(),
        _ => false,
    }
}

/// The stored settings, in a store of the test's own: Settings at `level`
/// in `lang`, as `edit` changes them.
pub fn store(level: Level, lang: &str, edit: impl FnOnce(&mut Settings)) {
    ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
    let mut settings = Settings {
        level,
        language: Some(lang.into()),
        ..Settings::default()
    };
    edit(&mut settings);
    settings.save();
}

/// The player's own announcer: a parameter, Mood, of its own, and a line.
pub fn own_announcer() -> ddi_library::announcer::Kept {
    let mut kept = ddi_library::announcer::Kept {
        name: "Mine".into(),
        ini: Some("[Parameters]\nList=Mood\n[Parameter Mood]\nType=Choice\nLabel=Mood\nChoices=Normal,Calm\n".into()),
        ..ddi_library::announcer::Kept::default()
    };
    kept.lines
        .insert("gameplay ready".into(), vec!["gameplay ready/a.ogg".into()]);
    kept
}

/// Actor `name` cut from `pixels` (a frame of `w`), `margin` virtual
/// pixels of ground round what shows of it.
pub struct Crop {
    /// RGBA rows.
    pub rgba: Vec<u8>,
    pub size: [u32; 2],
    /// The actor was whole on view (never where it has no bounds).
    pub whole: bool,
}

pub fn crop(w: &Window, pixels: &[u8], name: &str, margin: f32) -> Option<Crop> {
    let vis = w.ui.visible_bounds(name)?;
    let whole =
        w.ui.bounds(name)
            .is_some_and(|all| vis.iter().zip(all).all(|(a, b)| (a - b).abs() < 0.5));
    let vp = *w.ui.viewport();
    let a = vp.to_physical([vis[0] - margin, vis[1] - margin]);
    let b = vp.to_physical([vis[2] + margin, vis[3] + margin]);
    let [sw, sh] = w.size;
    let x0 = a[0].floor().clamp(0.0, sw as f32) as u32;
    let y0 = a[1].floor().clamp(0.0, sh as f32) as u32;
    let x1 = b[0].ceil().clamp(0.0, sw as f32) as u32;
    let y1 = b[1].ceil().clamp(0.0, sh as f32) as u32;
    if x1 <= x0 + 2 || y1 <= y0 + 2 {
        return None;
    }
    let mut rgba = Vec::with_capacity(((x1 - x0) * (y1 - y0) * 4) as usize);
    for y in y0..y1 {
        let i = ((y * sw + x0) * 4) as usize;
        rgba.extend_from_slice(&pixels[i..i + ((x1 - x0) * 4) as usize]);
    }
    Some(Crop {
        rgba,
        size: [x1 - x0, y1 - y0],
        whole,
    })
}

/// A phone's pixels at a ratio of 2 (an upright one, and 1688×780): its
/// layout as the web's.
pub fn phone_ratio(size: [u32; 2]) -> f32 {
    if size[0] < size[1] || size == [1688, 780] {
        2.0
    } else {
        1.0
    }
}

/// Settings over the start menu at `size` (its pixels at `ratio`), on its
/// home, with Settings' shared state; `setup` before the home is waited
/// for (a controller connected, the stored settings' preview).
pub fn settings_window(
    gpu: &mut Gpu,
    size: [u32; 2],
    ratio: f32,
    setup: impl FnOnce(&mut Window),
) -> Window {
    settings_window_in(gpu, size, ratio, None, None, setup)
}

/// [`settings_window`] over the library `songs` where one is given (its
/// song folders' rows), opened from `room` where one is given (as the
/// room's Room settings opens it: on This room, waited for).
pub fn settings_window_in(
    gpu: &mut Gpu,
    size: [u32; 2],
    ratio: f32,
    songs: Option<Rc<ddi_desktop::songs::Songs>>,
    room: Option<ddi_ui::state::room::SharedRoom>,
    setup: impl FnOnce(&mut Window),
) -> Window {
    settings_window_heard(gpu, size, ratio, songs, room, None, setup)
}

/// [`settings_window_in`] with `player` its sound previews' (a headless
/// one on a test's clock, which `setup`'s frames move), where one is
/// given; else nothing is heard.
pub fn settings_window_heard(
    gpu: &mut Gpu,
    size: [u32; 2],
    ratio: f32,
    songs: Option<Rc<ddi_desktop::songs::Songs>>,
    room: Option<ddi_ui::state::room::SharedRoom>,
    player: Option<ddi_desktop::preview::SharedPlayer>,
    setup: impl FnOnce(&mut Window),
) -> Window {
    ddi_ui::screens::options::forget_last_section();
    let fold: ddi_ui::dev_widgets::FoldFn =
        Rc::new(|s: &str| ddi_library::search::Fold::nfkd(&ddi_library::search::Nfkd, s));
    let (mut ui, env, _) = ddi_desktop::shell::theme_ui("start", fold);
    let css = [size[0] as f32 / ratio, size[1] as f32 / ratio];
    ui.handle(UiEvent::Resize { size: css, ratio });
    ui.set_design(ddi_ui::screens::design_for(&*env.look, css));
    // No sound device: nothing is heard but through a headless player.
    let in_room = room.is_some();
    let (screen, shared) = ddi_desktop::options::screen_in(&env, player, songs, room);
    ui.push(screen);
    let mut w = Window {
        shared: Some(shared),
        ..Window::new(ui, env, size)
    };
    setup(&mut w);
    if in_room {
        w.until(gpu, "This room", |env| {
            let st = env.state.borrow();
            st.options_view == "section" && st.section == ddi_ui::screens::options_room::SECTION
        });
    } else {
        w.until(gpu, "the home", |env| {
            env.state.borrow().options_view == "home"
        });
    }
    w
}

/// Section `id` opened from the home (Tab to its tile, Enter), its cards'
/// stills in.
pub fn open_section(gpu: &mut Gpu, w: &mut Window, id: &str) {
    let ids = w.env.state.borrow().option_sections.clone();
    let i = ids.iter().position(|s| s == id).expect("the section");
    for _ in 0..i {
        w.key(gpu, "Tab", "Tab");
    }
    w.frames(gpu, 2);
    w.key(gpu, "Enter", "Enter");
    w.until(gpu, "a section", |env| {
        env.state.borrow().options_view == "section"
    });
    assert_eq!(w.env.state.borrow().section, id);
    w.stills_in(gpu);
}

/// The open section from its top to its end, a picture a page
/// (`<what>-<page>`).
pub fn pages(gpu: &mut Gpu, w: &mut Window, what: &str, lang: &str) {
    let mut page = 0;
    loop {
        w.stills_in(gpu);
        w.shot(gpu, &format!("{what}-{page}"), lang);
        let before = w.env.state.borrow().scroll;
        // A page down: lines of cards until the scroll moves on.
        for _ in 0..4 {
            w.key(gpu, "ArrowDown", "ArrowDown");
        }
        w.frames(gpu, 2);
        if w.env.state.borrow().scroll == before {
            break;
        }
        page += 1;
        assert!(page < 12, "{what}: too long");
    }
}

/// The focus moved along the cards to row `id` (its home card).
pub fn to_row(gpu: &mut Gpu, w: &mut Window, id: &str) {
    if try_to_row(gpu, w, id) {
        return;
    }
    let st = w.env.state.borrow();
    panic!(
        "never reached {id}: at {} in {:?}, focus {:?}",
        st.option_id,
        st.option_rows,
        w.ui.focused()
    );
}

/// [`to_row`], not failing: whether it got there (never where the
/// section has no such row).
pub fn try_to_row(gpu: &mut Gpu, w: &mut Window, id: &str) -> bool {
    for _ in 0..400 {
        let (here, at) = {
            let st = w.env.state.borrow();
            let at = st.option_rows.iter().position(|r| r == id);
            (st.option_rows.iter().position(|r| *r == st.option_id), at)
        };
        let Some(at) = at else {
            return false;
        };
        if here == Some(at) {
            return true;
        }
        let k = if here.unwrap_or(0) < at {
            "ArrowRight"
        } else {
            "ArrowLeft"
        };
        w.key(gpu, k, k);
    }
    false
}

/// The open chooser or dial closed (Escape), its layer gone.
pub fn close(gpu: &mut Gpu, w: &mut Window) {
    w.key(gpu, "Escape", "Escape");
    w.until(gpu, "closed", |env| {
        let st = env.state.borrow();
        st.chooser.is_none() && st.dial.is_none()
    });
    gone(gpu, w);
}

/// [`close`], not failing: whether it closed and its layer left.
pub fn try_close(gpu: &mut Gpu, w: &mut Window) -> bool {
    w.key(gpu, "Escape", "Escape");
    w.try_until(gpu, |w| {
        let st = w.env.state.borrow();
        st.chooser.is_none()
            && st.dial.is_none()
            && !w.ui.layers().iter().any(|l| l.name == "chooser")
    })
}

/// Frames until the chooser's layer has left (its exit over: the focus is
/// the cards' again).
pub fn gone(gpu: &mut Gpu, w: &mut Window) {
    for _ in 0..super::SKIN_FRAMES {
        if !w.ui.layers().iter().any(|l| l.name == "chooser") {
            return;
        }
        w.tick(gpu);
    }
    panic!("the chooser's layer never left");
}
