//! Calibration's menu at `#/calibrate` and the credits at `#/credits`
//! (plan `ui-core`, step 6.4): our theme's page
//! (`ddi_ui::screens::page::PageScreen`) on the app's canvas over the
//! whole window, as song select and options are.
//!
//! - **Calibration**: what each test does, a button to start it (the run
//!   is the play route's `#/calibrate/run?mode=…`, as before, with the
//!   testing parameters kept: `crate::router::testing`), the offsets of
//!   every device, and resetting them (asked first).
//! - **Credits**: the web build's roll, compiled in
//!   (`credits/roll-web.json`, `xtask gen-credits`), as
//!   `ddi_ui::screens::credits_roll` (plan `credits`); its
//!   details fetched from `credits/credits.json` as the screen opens, and
//!   again when a pop-up opens while they are absent, and its closing
//!   line's face, Dosis, fetched then too; a pop-up's links
//!   open in a new tab from the press, a song's Go to the song opens song
//!   select on it.
//! - **Experimental settings** at `#/experimental`
//!   (`ddi_ui::screens::experimental`): the switches for testing the game,
//!   kept in the settings as they change.

use std::cell::RefCell;
use std::rc::Rc;

use crate::component::{Component, Context};
use ddi_ui::screens::calibration::{self, CalAct};
use ddi_ui::screens::page::{PAGE_CHANGED, PageCall, PageDoc, PageFeed, PageScreen, PageShell};
use ddi_ui::{Cx, UiRequest};

use crate::ui_host::{self, Host, UiPage};
use crate::router::Route;

/// Which page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Which {
    Start,
    Calibration,
    Credits,
    Experimental,
    /// A shared link that does not exist or expired (`crate::share`):
    /// why, and the way to the start menu.
    SharedGone(ddi_library::share::ShareError),
    /// The multiplayer prototype's home (`#/mp`), behind the hidden
    /// switch, and an invite's page (`#/mp/join/<invite>`,
    /// `crate::online`). The rooms are song select's (M7b,
    /// `select_page::Props::room`).
    Multiplayer,
    Invite(String),
    /// A room watched with its audience (`#/mp/watch/<link>`,
    /// `crate::online::audience`).
    Audience(String),
}

#[derive(Clone, PartialEq)]
pub(crate) struct Props {
    pub(crate) which: Which,
}

pub(crate) enum Msg {
    Credits(Result<String, String>),
    Failed(String),
}

pub(crate) struct PagePage {
    ui: UiPage,
    feed: PageFeed,
    /// The credits' details once read, for the roll.
    credits: ddi_ui::screens::credits_roll::CreditsFeed,
    host: Rc<RefCell<Option<std::rc::Weak<RefCell<Host>>>>>,
    /// The audience's page run while hidden (`crate::room::AudienceUnseen`).
    unseen: Option<crate::room::AudienceUnseen>,
}

impl Component for PagePage {
    type Message = Msg;
    type Properties = Props;

    fn create(ctx: &Context<Self>) -> Self {
        if ctx.props().which == Which::Credits {
            // Its closing line's face, fetched now and never before.
            crate::web::text::load_display_face();
            ctx.link().send_future(async {
                Msg::Credits(crate::songs::fetch_text("credits/credits.json").await)
            });
        }
        PagePage {
            ui: UiPage::default(),
            feed: Rc::new(RefCell::new(None)),
            credits: Rc::default(),
            host: Rc::new(RefCell::new(None)),
            unseen: None,
        }
    }

    fn rendered(&mut self, ctx: &Context<Self>, first_render: bool) {
        if first_render {
            self.start(ctx);
        }
    }

    fn update(&mut self, _ctx: &Context<Self>, msg: Self::Message) -> bool {
        match msg {
            Msg::Credits(r) => {
                *self.credits.borrow_mut() = Some(r.and_then(|t| ddi_ui::screens::credits::parse(&t)));
                if let Some(weak) = self.host.borrow().clone() {
                    ui_host::broadcast_soon(weak, PAGE_CHANGED);
                }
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
        self.unseen = None;
        self.ui.destroy(&["ui"]);
    }
}

impl PagePage {
    fn start(&mut self, ctx: &Context<Self>) {
        let theme = ui_host::theme_host();
        let env = theme.env().clone();
        let which = ctx.props().which.clone();
        let (name, doc) = match &which {
            Which::Start => ("start", PageDoc::default()),
            Which::Calibration => {
                // This screen now (round SF); the sound output as the
                // last play probed it, unknown before one.
                calibration::set_in_use(calibration::InUse {
                    display: Some(crate::web::display::fingerprint(60.0).id),
                    ..calibration::in_use()
                });
                ("calibration", calibration::stored_doc())
            }
            Which::Credits => ("credits", PageDoc::default()),
            Which::Experimental => ("experimental", PageDoc::default()),
            Which::SharedGone(why) => ("shared", shared_gone_doc(why)),
            Which::Multiplayer | Which::Invite(_) | Which::Audience(_) => {
                ("multiplayer", PageDoc::default())
            }
        };
        let shell: PageShell = {
            let env = env.clone();
            let feed = self.feed.clone();
            let which = which.clone();
            Rc::new(move |call, cx| match call {
                PageCall::Leave => {
                    cx.request(UiRequest::Back);
                    None
                }
                PageCall::Button(id) if which == Which::Calibration => {
                    calibration_button(&env, &feed, &id, cx)
                }
                PageCall::Button(id) if id == "home" => {
                    cx.request(UiRequest::Navigate(Route::Home.to_hash()));
                    None
                }
                PageCall::Button(_) | PageCall::Field { .. } => None,
            })
        };
        let screen = PageScreen::new(env.clone(), name, doc).with_shell(shell, self.feed.clone());
        // Calibration's Settings button: what the settings shortcut presses.
        let screen = if which == Which::Calibration {
            screen.with_settings_button("options")
        } else {
            screen
        };
        let mut ui = crate::ui_host::theme_ui();
        if which == Which::Start {
            let host = self.host.clone();
            ui.push(
                ddi_ui::screens::start::StartScreen::new(
                    theme.env().clone(),
                    false,
                    Rc::new(move |choice, cx| {
                        use ddi_ui::screens::start::Choice;
                        use ddi_ui::state::sound_check::Next;
                        // The sound output's check first, where it may be
                        // asked for: the menu leaves a moment later.
                        let next = match choice {
                            Choice::Singleplayer => Some(Next::Songs),
                            Choice::Multiplayer => Some(Next::Multiplayer),
                            _ => None,
                        };
                        if let (Some(next), Some(host)) = (next, host.borrow().clone())
                            && crate::sound_check::before(next, cx.in_gesture(), host)
                        {
                            return;
                        }
                        let route = match choice {
                            Choice::Multiplayer => Route::Multiplayer,
                            Choice::Singleplayer => {
                                // Stay inside the activating input, before route mounting.
                                if cx.in_gesture() {
                                    crate::select_preview::gesture();
                                }
                                Route::Songs
                            }
                            Choice::Options => Route::Options,
                            Choice::Credits => Route::Credits,
                            Choice::Quit => return,
                        };
                        cx.request(UiRequest::Navigate(route.to_hash()));
                    }),
                )
                .with_focus(crate::router::saved_focus())
                // Under the loader, which shows the title already.
                .in_place(crate::boot::shown()),
            );
        } else if which == Which::Multiplayer {
            multiplayer_arrived();
            ui.push(ddi_ui::screens::online_home::Home::new(
                env.clone(),
                crate::online::current(),
                online_shell(),
            ));
        } else if let Which::Invite(invite) = &which {
            multiplayer_arrived();
            ui.push(OnlineScreen::new(
                env.clone(),
                crate::online::current(),
                OnlinePage::Invite(invite.clone()),
                online_shell(),
            ));
        } else if let Which::Audience(link) = &which {
            multiplayer_arrived();
            ui.push(audience_screen(&env, link));
        } else if which == Which::Credits {
            let (feed, host) = (self.credits.clone(), self.host.clone());
            ui.push(ddi_ui::screens::credits_roll::CreditsRoll::new(
                env.clone(),
                ddi_ui::screens::credits::compiled(include_str!(
                    "../../../../credits/roll-web.json"
                )),
                self.credits.clone(),
                Rc::new(move |call, cx| {
                    use ddi_ui::screens::credits_roll::CreditsCall;
                    match call {
                        // Fetched once more (a pop-up opened while they
                        // were absent).
                        CreditsCall::FetchDetails => {
                            let (feed, host) = (feed.clone(), host.clone());
                            wasm_bindgen_futures::spawn_local(async move {
                                let r = crate::songs::fetch_text("credits/credits.json").await;
                                *feed.borrow_mut() =
                                    Some(r.and_then(|t| ddi_ui::screens::credits::parse(&t)));
                                if let Some(weak) = host.borrow().clone() {
                                    ui_host::broadcast_soon(weak, PAGE_CHANGED);
                                }
                            });
                        }
                        CreditsCall::Leave => cx.request(UiRequest::Back),
                        // As the play history's Go to the song does.
                        CreditsCall::GoToSong { song, chart, style } => {
                            let mut place = ddi_ui::state::place::MenuPlace::load();
                            ddi_ui::state::place::go_to(&mut place, &song, chart, None, &style);
                            place.save();
                            cx.request(UiRequest::Navigate(Route::Songs.to_hash()));
                        }
                    }
                }),
            ));
        } else if which == Which::Experimental {
            ui.push(ddi_ui::screens::experimental::screen(
                &env,
                ddi_ui::screens::experimental::stored(),
                Rc::new(|cx| cx.request(UiRequest::Back)),
                None,
                Some(Rc::new(crate::logging::Host)),
            ));
        } else {
            ui.push(screen);
        }
        let Some(started) = self.ui.start(ctx, ui, Some(theme), None, Msg::Failed) else {
            return;
        };
        *self.host.borrow_mut() = Some(Rc::downgrade(&started.0));
        if matches!(which, Which::Audience(_)) {
            self.unseen = Some(crate::room::audience_unseen(&started.0));
        }
        // The credits may have come first.
        if self.feed.borrow().is_some() {
            let doc = self.feed.borrow_mut().take().expect("checked");
            send(&self.feed, &self.host, doc);
        }
    }
}

use ddi_ui::screens::online::{OnlineCall, OnlinePage, OnlineScreen, OnlineShell};
use ddi_ui::state::online::Redirect;

/// A multiplayer route opened: a sign-in's return taken from its
/// address.
pub(crate) fn multiplayer_arrived() {
    let canceled = crate::router::query_param("signin").as_deref() == Some("canceled");
    crate::online::arrived(canceled);
}

/// Where signing in sends the page.
pub(crate) fn redirect(r: Redirect) {
    match r {
        Redirect::Page(path) => crate::online::leave_for_sign_in(&path),
        // Desktop's; the web leaves the page instead.
        Redirect::Browser(_) => {}
    }
}

/// The multiplayer pages' calls (`crate::online`).
fn online_shell() -> OnlineShell {
    Rc::new(|call, cx| match call {
        OnlineCall::Practice => cx.request(UiRequest::Navigate(Route::Room.to_hash())),
        OnlineCall::EnterRoom(id) => {
            cx.request(UiRequest::Navigate(Route::MpRoom { id }.to_hash()))
        }
        OnlineCall::OpenInvite(invite) => {
            cx.request(UiRequest::Navigate(Route::MpJoin { invite }.to_hash()))
        }
        OnlineCall::Watch { link, ticket } => {
            crate::online::seat_audience(&link, Some(ticket));
            cx.request(UiRequest::Navigate(Route::MpWatch { link }.to_hash()))
        }
        // In the press: the context the watched stages' music plays on.
        OnlineCall::WatchPressed => {
            if cx.in_gesture() {
                crate::online::audience_gesture();
            }
        }
        OnlineCall::Redirect(r) => redirect(r),
        OnlineCall::Leave => cx.request(UiRequest::Back),
    })
}

/// A room watched with its audience (`crate::online::audience`): its page
/// between stages; its stages' songs read from the room's share
/// (`crate::room::prepare_audience`).
fn audience_screen(env: &ddi_ui::screens::Env, link: &str) -> AudienceScreen {
    AudienceScreen::new(
        env.clone(),
        crate::online::audience(link),
        Rc::new(|call, cx| match call {
            AudienceCall::Prepare(job) => crate::room::prepare_audience(job),
            // In the press: the context the stage's music plays on (made
            // and started there, as the invite page's Watch does).
            AudienceCall::WatchPressed => {
                if cx.in_gesture() {
                    crate::online::audience_gesture();
                }
            }
            AudienceCall::Watch(order) => crate::online::watch_stage(*order, cx),
            AudienceCall::Redirect(r) => redirect(r),
            AudienceCall::Leave => {
                crate::online::discard_audience();
                cx.request(UiRequest::Navigate(Route::Multiplayer.to_hash()))
            }
        }),
    )
}

use ddi_ui::screens::audience::{AudienceCall, AudienceScreen};

/// Puts `doc` in the feed and tells the screen once the host is free.
fn send(feed: &PageFeed, host: &Rc<RefCell<Option<std::rc::Weak<RefCell<Host>>>>>, doc: PageDoc) {
    *feed.borrow_mut() = Some(doc);
    let Some(weak) = host.borrow().clone() else {
        return;
    };
    ui_host::broadcast_soon(weak, PAGE_CHANGED);
}

/// The page for a shared link that is gone: its one line and a button
/// to the start menu.
fn shared_gone_doc(why: &ddi_library::share::ShareError) -> PageDoc {
    use ddi_l10n::msg::errors as m;
    use ddi_ui::screens::page::Block;
    PageDoc {
        title: ddi_ui::screens::page::PageTitle::new(
            m::shared_page_title(),
            m::shared_page_heading(),
        ),
        blocks: vec![
            Block::Text(ddi_ui::screens::failures::share_load_text(why).into()),
            Block::Muted(m::shared_page_hint().into()),
            Block::Button {
                id: "home".into(),
                label: m::shared_page_home().into(),
                primary: true,
            },
        ],
    }
}

/// A calibration button: a run (with the session's testing parameters),
/// the options, or the reset, asked first.
fn calibration_button(
    env: &ddi_ui::screens::Env,
    feed: &PageFeed,
    id: &str,
    cx: &mut Cx,
) -> Option<PageDoc> {
    match calibration::button(id) {
        CalAct::Run(mode) => {
            let run = Route::CalibrateRun {
                mode,
                auto: false,
                bias_ms: 0,
            };
            cx.request(UiRequest::Navigate(crate::router::with_testing(
                run.to_hash(),
                &["auto", "bias"],
            )));
            None
        }
        CalAct::Options => {
            cx.request(UiRequest::Navigate(Route::Options.to_hash()));
            None
        }
        CalAct::ConfirmReset => {
            calibration::confirm_reset(env, feed, cx);
            None
        }
        CalAct::Nothing => None,
    }
}
