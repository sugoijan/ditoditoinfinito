//! The app's root: hash routing between the pages (song select, options,
//! the pages, the play route, the developer routes), each a component
//! (`crate::component`) made when its route is shown and taken down when
//! another is.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use gloo::events::EventListener;
use web_sys::Element;

use crate::component::{Callback, element, mount};
use crate::components::game_canvas::{self, GameCanvas, SongSource};
use crate::components::history_page::HistoryPage;
use crate::components::options_page::OptionsPage;
use crate::components::page_routes::{self, PagePage, Which};
use crate::components::select_page::SelectPage;
use crate::components::studio_page::StudioPage;
use crate::components::ui_dev::{self, UiDev};
use crate::components::ui_test::{self, UiTest};
use crate::components::video_check::{self, VideoCheck};
use crate::router::{PlayRoute, Route};
use crate::web::gfx::BackendPreference;

pub(crate) struct App {
    weak: Weak<RefCell<App>>,
    root: Element,
    route: Route,
    /// The page shown, and what it was made for (a new key makes it
    /// again).
    page: Option<Box<dyn Any>>,
    key: String,
    /// Bumped when the play screen asks to start over: part of its key.
    play_mounts: u32,
    _hash: Option<EventListener>,
    /// Back, Forward and our own `go`s: the history's entry is another.
    _pop: Option<EventListener>,
    _lost: crate::web::screen::Listener,
}

/// A page that is plain DOM (no route by that name).
struct Plain(web_sys::HtmlElement);

impl Drop for Plain {
    fn drop(&mut self) {
        self.0.remove();
    }
}

/// Starts the app in `root`; it lives as long as the page.
pub(crate) fn start(root: Element) {
    let app = Rc::new_cyclic(|weak: &Weak<RefCell<App>>| {
        let hash = web_sys::window().map(|w| {
            let weak = weak.clone();
            EventListener::new(&w, "hashchange", move |_| {
                crate::router::history_changed();
                later(&weak, |a| a.show())
            })
        });
        let pop = web_sys::window()
            .map(|w| EventListener::new(&w, "popstate", |_| crate::router::history_changed()));
        let lost = {
            let weak = weak.clone();
            // A screen on the device starts over on the new one.
            crate::web::screen::on_lost(move || later(&weak, |a| a.show()))
        };
        RefCell::new(App {
            weak: weak.clone(),
            root,
            route: Route::current(),
            page: None,
            key: String::new(),
            play_mounts: 0,
            _hash: hash,
            _pop: pop,
            _lost: lost,
        })
    });
    app.borrow_mut().show();
    // The SVG worker's module fetched and compiled now, under the boot
    // shell, for the start menu's rain (its atlas is an SVG): otherwise
    // the first SVG asked for pays for it, and the rain comes late.
    crate::web::svg::warm();
    // The boot shell stays until the device is there (or known not to
    // be), every face loaded (or failed to), and the first screen is at
    // rest with its textures in: the first paint has what it draws with,
    // in its own font, whole. Each moves the bar, the screen its last
    // stretch (`boot::settling`).
    let faces = crate::web::text::faces();
    let steps = faces.len() + 1;
    // The first screen's stretch, against a face's or the device's: it
    // takes the longest (the skin among it), and its progress is told.
    const SCREEN_WEIGHT: f64 = 6.0;
    let done = Rc::new(Cell::new(0));
    let step = move || {
        done.set(done.get() + 1);
        let ratio = done.get() as f64 / (steps as f64 + SCREEN_WEIGHT);
        crate::boot::progress(ratio);
        if done.get() == steps {
            crate::boot::ready_when_settled(ratio);
        }
    };
    for face in faces {
        let step = step.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let _ = wasm_bindgen_futures::JsFuture::from(face).await;
            step();
        });
    }
    wasm_bindgen_futures::spawn_local(async move {
        let _ = crate::web::screen::gfx().await;
        step();
    });
    // Never longer than this, should the adapter not answer or a face
    // crawl in.
    gloo::timers::callback::Timeout::new(8000, crate::boot::ready).forget();
    // Stage 2 of a room's song list: this device's default for how much
    // of a room's list it downloads ahead (a phone or a browser asked to
    // save data: Likely next), and the songs of rooms left before (a
    // crash, a closed tab) deleted, well after the boot (the room the page
    // opens on kept: a reload of it).
    ddi_ui::state::settings::set_device_room_ahead(device_room_ahead());
    gloo::timers::callback::Timeout::new(15_000, || {
        let keep = match Route::current() {
            Route::MpRoom { id } => Some(id),
            Route::Play(p) => p.room,
            _ => None,
        };
        crate::room_store::sweep(keep);
    })
    .forget();
    // The page's for good.
    std::mem::forget(app);
}

/// This device's default for downloading a room's songs ahead: Likely
/// next where the browser asks to save data (`navigator.connection.saveData`)
/// or the screen is a phone's (under 600 CSS pixels its short side), else
/// Everything.
fn device_room_ahead() -> ddi_ui::state::settings::RoomAhead {
    use ddi_ui::state::settings::RoomAhead;
    if phone_or_saving() {
        RoomAhead::LikelyNext
    } else {
        RoomAhead::Everything
    }
}

/// Whether the browser asks to save data (`navigator.connection.saveData`)
/// or the screen is a phone's (under 600 CSS pixels its short side): a
/// phone's defaults (the room's songs ahead; Settings' pictures drawn
/// ahead, round PL, `crate::chooser_stills::small`).
pub(crate) fn phone_or_saving() -> bool {
    let Some(w) = web_sys::window() else {
        return false;
    };
    let save = js_sys::Reflect::get(&w.navigator(), &"connection".into())
        .ok()
        .filter(|c| c.is_object())
        .and_then(|c| js_sys::Reflect::get(&c, &"saveData".into()).ok())
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let phone = w.screen().ok().is_some_and(|s| {
        let (a, b) = (s.width().unwrap_or(0), s.height().unwrap_or(0));
        a > 0 && b > 0 && a.min(b) < 600
    });
    save || phone
}

/// Runs `f` on the app after the code running now (an event's handler, a
/// page's message): a page is never taken down from inside its own call.
fn later(weak: &Weak<RefCell<App>>, f: impl FnOnce(&mut App) + 'static) {
    let weak = weak.clone();
    wasm_bindgen_futures::spawn_local(async move {
        if let Some(app) = weak.upgrade() {
            f(&mut app.borrow_mut());
        }
    });
}

impl App {
    /// The page for the address now: made again when its key changed (a
    /// new route, a lost device for the pages keyed by it, the play
    /// starting over).
    fn show(&mut self) {
        self.route = Route::current();
        // Chart ratings looked for on every route (round Z1): an option
        // turned On in Options (`Settings::show_ratings`) starts them on
        // the way back, not only at the next load.
        crate::ratings::kick();
        let losses = crate::web::screen::losses();
        let key = match &self.route {
            Route::Play(_) | Route::CalibrateRun { .. } | Route::MpWatchStage { .. } => {
                format!("{}#{}", self.route.to_hash(), self.play_mounts)
            }
            Route::Home | Route::Songs | Route::UiTest { .. } | Route::UiDev { .. } => {
                format!("{}#lost{losses}", self.route.to_hash())
            }
            // Drawn on the new device as they are (the section, the row,
            // a dialog open): their host follows the loss itself
            // (`ui_host::device_lost`).
            Route::Options
            | Route::Credits
            | Route::Calibrate
            | Route::Studio
            | Route::Experimental => {
                self.route.to_hash()
            }
            // The preview takes new parameters as they come.
            Route::SkinPreview { .. } => "skin-preview".into(),
            _ => self.route.to_hash(),
        };
        if key == self.key {
            if let (Route::SkinPreview { params }, Some(page)) = (&self.route, &self.page)
                && let Some(p) = page.downcast_ref::<crate::components::skin_preview::SkinPreview>()
            {
                p.set_params(params);
            }
            return;
        }
        self.key = key;
        // The page leaves first: it hands the canvas back.
        self.page = None;
        self.page = Some(self.make());
    }

    fn make(&self) -> Box<dyn Any> {
        let root = &self.root;
        let restart: Callback<()> = {
            let weak = self.weak.clone();
            Callback::from(move |()| {
                later(&weak, |a| {
                    a.play_mounts += 1;
                    a.show();
                })
            })
        };
        match &self.route {
            // Title menu and song select share the canvas UI host.
            Route::Home => Box::new(mount::<PagePage>(
                root,
                "main",
                page_routes::Props {
                    which: Which::Start,
                },
            )),
            Route::Songs => Box::new(mount::<SelectPage>(
                root,
                "main",
                crate::components::select_page::Props::default(),
            )),
            Route::Shared { id } => Box::new(mount::<crate::components::shared_page::SharedPage>(
                root,
                "main",
                crate::components::shared_page::Props { id: id.clone() },
            )),
            // A kept play watched again (or its results): read first.
            Route::Play(PlayRoute {
                replay: Some(id),
                view_results,
                force_gl,
                slow,
                ..
            }) => Box::new(mount::<crate::replay::ReplayLoader>(
                root,
                "div",
                crate::replay::Props {
                    id: id.clone(),
                    view_results: *view_results,
                    backend: if *force_gl {
                        BackendPreference::WebGl2
                    } else {
                        BackendPreference::Auto
                    },
                    slow: *slow,
                    restart,
                },
            )),
            // A stage the room has not handed over (a reload, an old
            // address): its room's page in its place (an online room's
            // where the address names one, else the practice room's),
            // which hands its stage over again where it is still to play
            // (review3 web-5).
            Route::Play(PlayRoute {
                stage: Some(id),
                room,
                ..
            }) if crate::room::playing(*id).is_none() => {
                let which = match room {
                    Some(id) => crate::room::RoomRoute::Online(id.clone()),
                    None => crate::room::RoomRoute::Practice,
                };
                which.route().return_to();
                Box::new(mount::<SelectPage>(
                    root,
                    "main",
                    crate::components::select_page::Props {
                        shared: false,
                        room: Some(which),
                    },
                ))
            }
            Route::Play(PlayRoute {
                song,
                chart,
                cpu,
                force_gl,
                auto,
                auto_pad,
                bias_ms,
                slow,
                edit,
                scene,
                stage,
                ..
            }) => Box::new(mount::<GameCanvas>(
                root,
                "div",
                game_canvas::Props {
                    restart,
                    source: SongSource::Song {
                        id: song.clone(),
                        chart: *chart,
                    },
                    auto: *auto || cpu.is_some(),
                    cpu: cpu.clone(),
                    auto_pad: *auto_pad,
                    auto_bias: *bias_ms as f64 / 1000.0,
                    slow: *slow,
                    backend: if *force_gl {
                        BackendPreference::WebGl2
                    } else {
                        BackendPreference::Auto
                    },
                    replay: None,
                    edit: *edit,
                    scene: scene.clone(),
                    room_stage: stage.and_then(crate::room::playing),
                    watch: None,
                },
            )),
            // The chart editor on a song (`docs/plans/editor.md`).
            Route::Edit { song, chart } => {
                Box::new(mount::<crate::components::edit_page::EditPage>(
                    root,
                    "main",
                    crate::components::edit_page::Props {
                        song: song.clone(),
                        chart: *chart,
                    },
                ))
            }
            Route::CalibrateRun {
                mode,
                auto,
                bias_ms,
            } => Box::new(mount::<GameCanvas>(
                root,
                "div",
                game_canvas::Props {
                    restart,
                    source: SongSource::Calibration(crate::calibration::CalMode::parse(mode)),
                    auto: *auto,
                    cpu: None,
                    auto_pad: false,
                    auto_bias: *bias_ms as f64 / 1000.0,
                    slow: false,
                    backend: BackendPreference::Auto,
                    replay: None,
                    edit: false,
                    scene: None,
                    room_stage: None,
                    watch: None,
                },
            )),
            // Credits and calibration's menu, our theme's pages on the
            // canvas (step 6.4).
            Route::Multiplayer => Box::new(mount::<PagePage>(
                root,
                "main",
                page_routes::Props {
                    which: Which::Multiplayer,
                },
            )),
            // The room's song select (M7b): the practice room's, an online
            // room's.
            Route::Room => Box::new(mount::<SelectPage>(
                root,
                "main",
                crate::components::select_page::Props {
                    shared: false,
                    room: Some(crate::room::RoomRoute::Practice),
                },
            )),
            Route::MpJoin { invite } => Box::new(mount::<PagePage>(
                root,
                "main",
                page_routes::Props {
                    which: Which::Invite(invite.clone()),
                },
            )),
            Route::MpAudience { link } => Box::new(mount::<PagePage>(
                root,
                "main",
                page_routes::Props {
                    which: Which::Invite(link.clone()),
                },
            )),
            // A stage watched with the audience: the play's spectator view
            // on the stage's song (read from the room's share), the seat in
            // the room's place.
            Route::MpWatchStage { link } if crate::online::watching(link).is_some() => {
                let order = crate::online::watching(link).expect("checked");
                let gl = crate::router::testing()
                    .split('&')
                    .any(|kv| kv == "gfx=gl");
                Box::new(mount::<GameCanvas>(
                    root,
                    "div",
                    game_canvas::Props {
                        restart,
                        source: SongSource::Song {
                            id: order.song.id.clone(),
                            chart: order.chart.index,
                        },
                        auto: false,
                        cpu: None,
                        auto_pad: false,
                        auto_bias: 0.0,
                        slow: false,
                        backend: if gl {
                            BackendPreference::WebGl2
                        } else {
                            BackendPreference::Auto
                        },
                        replay: None,
                        edit: false,
                        scene: None,
                        room_stage: Some(order),
                        watch: Some(link.clone()),
                    },
                ))
            }
            // Its address with no stage handed over (a reload): the
            // audience's page in its place, which hands the stage over again
            // as it stands.
            Route::MpWatchStage { link } => {
                Route::MpWatch { link: link.clone() }.return_to();
                Box::new(mount::<PagePage>(
                    root,
                    "main",
                    page_routes::Props {
                        which: Which::Audience(link.clone()),
                    },
                ))
            }
            Route::MpWatch { link } => Box::new(mount::<PagePage>(
                root,
                "main",
                page_routes::Props {
                    which: Which::Audience(link.clone()),
                },
            )),
            Route::MpRoom { id } => Box::new(mount::<SelectPage>(
                root,
                "main",
                crate::components::select_page::Props {
                    shared: false,
                    room: Some(crate::room::RoomRoute::Online(id.clone())),
                },
            )),
            Route::History => Box::new(mount::<HistoryPage>(root, "main", ())),
            Route::Credits => Box::new(mount::<PagePage>(
                root,
                "main",
                page_routes::Props {
                    which: Which::Credits,
                },
            )),
            Route::Calibrate => Box::new(mount::<PagePage>(
                root,
                "main",
                page_routes::Props {
                    which: Which::Calibration,
                },
            )),
            Route::Experimental => Box::new(mount::<PagePage>(
                root,
                "main",
                page_routes::Props {
                    which: Which::Experimental,
                },
            )),
            // Options, our theme's screen on the canvas (step 6.3).
            Route::Options => Box::new(mount::<OptionsPage>(root, "main", ())),
            // The announcer studio, a page of our theme's.
            Route::Studio => Box::new(mount::<StudioPage>(root, "main", ())),
            Route::VideoCheck { sources, decoder } => Box::new(mount::<VideoCheck>(
                root,
                "main",
                video_check::Props {
                    sources: sources.clone(),
                    decoder: decoder.clone(),
                },
            )),
            Route::SkinPreview { params } => {
                Box::new(crate::components::skin_preview::mount(root, params))
            }
            Route::UiTest { params } => Box::new(mount::<UiTest>(
                root,
                "main",
                ui_test::Props {
                    params: params.clone(),
                },
            )),
            // Keyed by the screen too: a new `screen` in the address starts
            // the page over on that screen.
            Route::UiDev { screen } => Box::new(mount::<UiDev>(
                root,
                "main",
                ui_dev::Props {
                    screen: screen.clone(),
                },
            )),
            Route::NotFound(p) => {
                let main = element(root, "main", "shell");
                element(&main, "p", "")
                    .set_text_content(Some(&ddi_l10n::msg::shell::not_found(p.as_str())));
                let a = element(&main, "a", "");
                let _ = a.set_attribute("href", &Route::Home.to_hash());
                a.set_text_content(Some(&ddi_l10n::msg::shell::home()));
                Box::new(Plain(main))
            }
        }
    }
}
