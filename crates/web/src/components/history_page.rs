//! The play history at `#/history` (`ddi_ui::screens::history`,
//! `docs/plans/play-history.md`, "The history screen"): every kept play
//! over the library, our theme's screen on the app's canvas. Results and
//! Watch replay go to the play route's replays (`#/play?replay=<id>`),
//! Remove is song select's plays list's removal (`crate::history`), and
//! Go to the song moves song select's place to the song
//! (`ddi_ui::state::place::go_to`) and opens song select. The web has no
//! song sources: a found song's play says so.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use ddi_ui::screens::history::{HistoryCall, HistoryScreen, HistorySource, SongsRead};
use ddi_ui::state::place::MenuPlace;
use ddi_ui::{Cx, UiRequest};

use crate::component::{Component, Context};
use crate::router::{PlayRoute, Route};
use crate::settings::Settings;
use crate::songs::Library;
use crate::ui_host::{self, UiPage};

pub(crate) enum Msg {
    Library(Result<Library, String>),
    /// The play history changed (`crate::history::watch`).
    Changed,
    Failed(String),
}

/// What the screen reads while the page is up.
struct Shared {
    library: RefCell<Option<Library>>,
    /// Whether the library is read: until it is, the plays are not
    /// listed (each would read as a song gone); where it could not be
    /// read (the imported songs, or all), the screen says so.
    songs_read: Cell<SongsRead>,
    /// Bumped whenever the library was read: the screen names its songs
    /// again (the history's changes it follows by the plays' own
    /// generation).
    version: Cell<u64>,
}

impl Default for Shared {
    fn default() -> Shared {
        Shared {
            library: RefCell::default(),
            songs_read: Cell::new(SongsRead::Reading),
            version: Cell::default(),
        }
    }
}

pub(crate) struct HistoryPage {
    ui: UiPage,
    shared: Rc<Shared>,
}

impl Component for HistoryPage {
    type Message = Msg;
    type Properties = ();

    fn create(ctx: &Context<Self>) -> Self {
        ctx.link()
            .send_future(async { Msg::Library(Library::load().await) });
        {
            let link = ctx.link().clone();
            crate::history::watch(Some(Rc::new(move || link.send_message(Msg::Changed))));
        }
        HistoryPage {
            ui: UiPage::default(),
            shared: Rc::default(),
        }
    }

    fn rendered(&mut self, ctx: &Context<Self>, first_render: bool) {
        if first_render {
            self.start(ctx);
        }
    }

    fn update(&mut self, _ctx: &Context<Self>, msg: Self::Message) -> bool {
        match msg {
            Msg::Library(r) => {
                let read = match r {
                    Ok(l) => {
                        let read = if l.imported_error.is_some() {
                            SongsRead::Failed
                        } else {
                            SongsRead::In
                        };
                        *self.shared.library.borrow_mut() = Some(l);
                        read
                    }
                    Err(e) => {
                        ddi_log::warn!(
                            target: "ddi::history",
                            error = %ddi_session::said::js_error(&e),
                            "the play history's library was not read"
                        );
                        SongsRead::Failed
                    }
                };
                self.shared.songs_read.set(read);
                self.shared.version.set(self.shared.version.get() + 1);
                self.wake();
                false
            }
            Msg::Changed => {
                self.wake();
                false
            }
            Msg::Failed(e) => {
                self.ui.fail(e);
                true
            }
        }
    }

    fn view(&self, ctx: &Context<Self>) {
        self.ui.view(ctx, "select-page");
    }

    fn destroy(&mut self, _ctx: &Context<Self>) {
        crate::history::watch(None);
        self.ui.destroy(&["ui"]);
    }
}

impl HistoryPage {
    /// What the screen reads changed: it looks again at its next frame.
    fn wake(&self) {
        if let Some((host, ..)) = &self.ui.started {
            ui_host::wake(host);
        }
    }

    fn start(&mut self, ctx: &Context<Self>) {
        let theme = ui_host::theme_host();
        let env = theme.env().clone();
        let plays = crate::history::plays();
        let shell = Rc::new(|call: HistoryCall, cx: &mut Cx| {
            act(call, cx);
            true
        });
        let mut source = HistorySource::new(
            plays,
            Rc::new({
                let shared = self.shared.clone();
                move || {
                    let settings = Settings::cached();
                    shared
                        .library
                        .borrow()
                        .as_ref()
                        .map(|l| crate::select_data::history_songs(l, &settings))
                        .unwrap_or_default()
                }
            }),
            shell,
        );
        source.library = Rc::new({
            let shared = self.shared.clone();
            move || shared.version.get()
        });
        source.songs_read = Rc::new({
            let shared = self.shared.clone();
            move || shared.songs_read.get()
        });
        source.tz = Rc::new(crate::history::tz_minutes);
        source.now = Rc::new(js_sys::Date::now);
        let mut ui = ui_host::theme_ui();
        ui.push(HistoryScreen::new(env, source));
        self.ui.start(ctx, ui, Some(theme), None, Msg::Failed);
    }
}

/// What the screen asked for.
fn act(call: HistoryCall, cx: &mut Cx) {
    let replay = |id: &str, results: bool| {
        crate::router::with_testing(
            Route::Play(PlayRoute::replay(id, results)).to_hash(),
            &["gfx", "slow"],
        )
    };
    match call {
        HistoryCall::Results(id) => cx.request(UiRequest::Navigate(replay(&id, true))),
        HistoryCall::Watch(id) => cx.request(UiRequest::Navigate(replay(&id, false))),
        HistoryCall::GoToSong {
            song,
            chart,
            pack,
            style,
        } => {
            let mut place = MenuPlace::load();
            ddi_ui::state::place::go_to(&mut place, &song, chart, pack.as_deref(), &style);
            place.save();
            cx.request(UiRequest::Navigate(Route::Songs.to_hash()));
        }
        HistoryCall::Remove(id) => crate::history::remove_play(&id),
        // No song sources on the web: the screen offers no Play.
        HistoryCall::Play { .. } => {}
        HistoryCall::Leave => cx.request(UiRequest::Back),
    }
}
