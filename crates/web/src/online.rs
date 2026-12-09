//! Invite-only online rooms on the web (`docs/plans/multiplayer-prototype-progress.md`,
//! M5c): the UI core's online state (`ddi_ui::state::online`) kept for
//! the session, its HTTP through `fetch` to the private server
//! (`crate::share::base`, `api` beside the page; the session is the
//! server's HttpOnly cookie, never read here) and a room's socket
//! through the browser's `WebSocket`.
//!
//! Signing in leaves the page for the server's sign-in (Twitch), which
//! comes back to `#/mp`, `#/mp/join/<invite>` or `#/mp/room/<id>`
//! (`?signin=canceled` when it was); what it was for (a room to make, an
//! invite to join) is kept in `sessionStorage` across the trip
//! ([`AFTER`]).
//!
//! A room's stage songs (M5d) go through `crate::room`: the host's pick
//! uploaded as the room's share under its grant (`crate::share`), the
//! others' read from it.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use ddi_platform::storage::{self, Area};
use ddi_room::{ClientId, RoomId, Transport, TransportEvent};
use ddi_ui::state::online::api::{ApiRequest, ApiResponse, Method};
use ddi_ui::state::online::{
    Dest, Http, Kept, Online, OnlineConfig, Platform, SharedOnline, SignIn,
};
use ddi_ui::state::audience::{AudienceClient, SharedAudience};
use ddi_ui::state::room::{RoomClient, SharedRoom, StageOrder};

use crate::web::audio::WebAudio;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

/// `sessionStorage`: where signing in was going when the page left for it.
const AFTER: &str = "ddi.mp.after";

/// The person's Twitch access, for Settings' row (round TW1b), as
/// Settings follows it each frame (round PC). The session is the server's
/// HttpOnly cookie, which the page cannot read: asked of the server where
/// this browser used a Twitch feature (`Settings::twitch_used`, written
/// only while signed in) and nobody asked yet this page load, the answer
/// taken as it comes; elsewhere nothing is asked (round TW7) and the row
/// says it was not checked, its Check asking.
pub(crate) fn twitch_row() -> ddi_ui::screens::options_model::TwitchRow {
    KEPT.with(|k| {
        k.settings_twitch(
            || {
                !ddi_ui::state::settings::Settings::cached()
                    .twitch_used
                    .is_empty()
            },
            now_ms(),
            current,
        )
    })
    .unwrap_or(ddi_ui::screens::options_model::TwitchRow {
        status: ddi_ui::screens::options_model::TwitchStatus::Unasked,
        ..Default::default()
    })
}

/// Settings' Twitch access Check (round PC): who is signed in asked now.
pub(crate) fn check_twitch() {
    KEPT.with(|k| k.check_twitch(current));
}

/// Options → Data and privacy's Disconnect (round TW1b): deleted on the server, the
/// kept room's Twitch setting off where it was this person's.
pub(crate) fn disconnect_twitch() {
    KEPT.with(Kept::disconnect_twitch);
}

/// Options' "Twitch chat in rooms" turned on without the chat's scope
/// (round TW3): the page leaves for the trip through Twitch for `chat`,
/// back to the room kept, else home, where the setting is made by itself
/// once the access has the scope (`Online::connect_twitch_chat`).
pub(crate) fn connect_twitch_chat(level: ddi_chat::Level) {
    let dest = KEPT.with(Kept::room_id).map_or(Dest::Home, Dest::Room);
    let path = {
        let online = current();
        let mut o = online.borrow_mut();
        o.connect_twitch_chat(dest, level);
        match o.take_redirect() {
            Some(ddi_ui::state::online::Redirect::Page(p)) => Some(p),
            _ => None,
        }
    };
    if let Some(p) = path {
        leave_for_sign_in(&p);
    }
}

thread_local! {
    /// The session's online state, the online room shown last and the
    /// room watched with its audience.
    static KEPT: Kept = const { Kept::with_on_left(forget_store_of) };
    /// The first ticket a seat was given on the invite's page, for the
    /// audience's page to open its socket with (by link).
    static TICKET: RefCell<Option<(String, String)>> = const { RefCell::new(None) };
    /// The stage handed over to watch with the audience ([`watch_stage`]).
    static WATCHING: RefCell<Option<Watching>> = const { RefCell::new(None) };
    /// The audience's audio context between its stages ([`audience_gesture`]).
    static AUDIO: RefCell<Option<WebAudio>> = const { RefCell::new(None) };
    /// A run of the rooms left ([`drive_leaving`]) is due.
    static LEAVING_DUE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// How often rooms left with their socket down are driven, milliseconds.
const LEAVING_EVERY_MS: u32 = 200;

/// The rooms left whose Leave their room has not read yet (their socket
/// was down: review 2026-11-22, room-client 4) driven on a timer while
/// any is (`Kept::drive_leaving`), whatever page shows.
fn drive_leaving() {
    if !KEPT.with(Kept::leaving) || LEAVING_DUE.replace(true) {
        return;
    }
    gloo::timers::callback::Timeout::new(LEAVING_EVERY_MS, || {
        LEAVING_DUE.set(false);
        if KEPT.with(|k| k.drive_leaving(now_ms())) {
            drive_leaving();
        }
    })
    .forget();
}

/// A stage handed over to watch with the room's audience.
struct Watching {
    link: String,
    order: Rc<StageOrder>,
    audience: SharedAudience,
}

/// A seat in a room's audience was given by `link` (its first socket's
/// `ticket`): the audience's page opens it.
pub(crate) fn seat_audience(link: &str, ticket: Option<String>) {
    // The seat before goes; the context the Watch press made stays for
    // this one's stages.
    drop_seat();
    TICKET.with_borrow_mut(|t| *t = ticket.map(|t| (link.to_string(), t)));
}

/// The room watched by `link`'s client, made (its seat asked for) at
/// first (`docs/plans/multiplayer-audience.md`).
pub(crate) fn audience(link: &str) -> SharedAudience {
    KEPT.with(|k| {
        k.audience_or(link, || {
            WATCHING.with_borrow_mut(|w| *w = None);
            let ticket = TICKET.with_borrow_mut(|t| t.take_if(|(l, _)| l == link).map(|(_, t)| t));
            // TESTING ONLY (`mpfakeseat=1`): a seat in a fake room's
            // audience in the page (`crate::fake_seat`).
            let client = if crate::fake_seat::on() {
                crate::fake_seat::seat(link, ticket)
            } else {
                AudienceClient::new(
                    current(),
                    link,
                    Box::new(WebSocketTransport {
                        audience: true,
                        ..Default::default()
                    }),
                    ticket,
                    now_ms(),
                )
            };
            Rc::new(RefCell::new(client))
        })
    })
}

/// The audience's seat kept for the session, if any.
pub(crate) fn kept_audience() -> Option<SharedAudience> {
    KEPT.with(|k| k.audience().map(|(_, a)| a))
}

/// The audience's seat kept, by its link, if any.
pub(crate) fn kept_audience_link() -> Option<(String, SharedAudience)> {
    KEPT.with(Kept::audience)
}

/// Stop watching: the seat forgotten (its socket closed), and the context
/// its stages' music played on closed (review3 web-7: `WebAudio`'s drop
/// closes it).
pub(crate) fn discard_audience() {
    drop_seat();
    AUDIO.with_borrow_mut(|a| *a = None);
}

/// The seat and its stage handed over forgotten (its socket closed).
fn drop_seat() {
    WATCHING.with_borrow_mut(|w| *w = None);
    KEPT.with(Kept::discard_audience);
}

/// A stage of the room watched with its audience, handed over by its
/// page: kept for its own route (`#/mp/watch/<link>/stage`, the play's
/// spectator view: `components::game_canvas` with the seat in the room's
/// place, [`audience_stage`]), with a running audio context where the
/// browser gives one without a press ([`stage_audio`]), and opened. A
/// member's stage route is left as it is.
pub(crate) fn watch_stage(order: StageOrder, cx: &mut ddi_ui::Cx) {
    let Some((link, audience)) = KEPT.with(Kept::audience) else {
        return;
    };
    if let Some(audio) = stage_audio(cx.in_gesture()) {
        crate::web::audio::keep_for_play(&order.song.id, order.chart.index, audio);
    }
    WATCHING.with_borrow_mut(|w| {
        *w = Some(Watching {
            link: link.clone(),
            order: Rc::new(order),
            audience,
        })
    });
    let route = crate::router::Route::MpWatchStage { link };
    cx.request(ddi_ui::UiRequest::Navigate(route.to_hash()));
}

/// The watched stage's order kept for `link`'s stage route, if one was
/// handed over (none after a reload: the route shows the audience's page,
/// which hands the stage over again as it stands).
pub(crate) fn watching(link: &str) -> Option<Rc<StageOrder>> {
    WATCHING.with_borrow(|w| {
        w.as_ref()
            .filter(|w| w.link == link)
            .map(|w| w.order.clone())
    })
}

/// The stage handed over to watch with the audience, while it is.
pub(crate) fn watching_stage() -> Option<ddi_room::StageId> {
    WATCHING.with_borrow(|w| w.as_ref().map(|w| w.order.stage))
}

/// The watched stage's play is over (its end, or a skip): its route shows
/// the audience's page from now on.
pub(crate) fn stage_over() {
    WATCHING.with_borrow_mut(|w| *w = None);
}

/// The seat whose stage `order` is, where it was handed over to watch with
/// the room's audience (its play is fed by it, reports nothing, and goes
/// back to the audience's page).
pub(crate) fn audience_stage(order: &StageOrder) -> Option<SharedAudience> {
    if !order.for_audience() {
        return None;
    }
    WATCHING.with_borrow(|w| {
        w.as_ref()
            .filter(|w| w.order.stage == order.stage)
            .map(|w| w.audience.clone())
    })
}

/// The audience's Watch press (inside it: `OnlineCall::WatchPressed`):
/// the context its stages' music plays on, made and started there, as
/// every browser allows (Safari only there).
pub(crate) fn audience_gesture() {
    AUDIO.with_borrow_mut(|a| match a {
        Some(audio) => audio.resume_now(),
        None => {
            if let Ok(audio) = WebAudio::new() {
                audio.resume_now();
                *a = Some(audio);
            }
        }
    });
}

/// A watched stage's play is over: its context kept for the next stage
/// (made in a press: Safari starts no other), its sounds stopped.
pub(crate) fn keep_stage_audio(mut audio: WebAudio) {
    audio.stop_all();
    audio.set_master_volume(1.0);
    AUDIO.with_borrow_mut(|a| *a = Some(audio));
}

/// The context a watched stage plays its music on, running: the one kept
/// from the Watch press or the last stage, or one made now where the
/// browser lets it start (in a press, or once the page has had one:
/// Chrome's and Firefox's rule, `web::autoplay::may_start`). `None`:
/// the play's prompt asks for one tap, then the stage plays from where it
/// stands.
fn stage_audio(in_gesture: bool) -> Option<WebAudio> {
    let kept = AUDIO.with_borrow_mut(Option::take);
    let audio = match kept {
        Some(a) if in_gesture || a.running() || crate::web::autoplay::may_start() => a,
        Some(a) => {
            // Kept for a press that may still come (the prompt's).
            AUDIO.with_borrow_mut(|k| *k = Some(a));
            return None;
        }
        None if in_gesture || crate::web::autoplay::may_start() => WebAudio::new().ok()?,
        None => return None,
    };
    audio.resume_now();
    audio.set_master_volume(1.0);
    Some(audio)
}

/// The rooms' steady clock (`crate::room::now_ms`).
fn now_ms() -> u64 {
    crate::room::now_ms()
}

/// The game's page, where invite links open.
fn site() -> String {
    web_sys::window()
        .and_then(|w| {
            let l = w.location();
            Some(format!("{}{}", l.origin().ok()?, l.pathname().ok()?))
        })
        .unwrap_or_else(|| "https://sugoijan.dev/ditoditoinfinito/".into())
}

/// The signed-in player's display name, where this session's online
/// state exists and is signed in (never made for the asking): CPU
/// practice's own row shows it with a "You" badge.
pub(crate) fn signed_in_name() -> Option<String> {
    KEPT.with(Kept::signed_in_name)
}

/// The session's online state, made at first.
pub(crate) fn current() -> SharedOnline {
    // TESTING ONLY (`mpfakeseat=1`): the signed-out viewer over the fake
    // room in the page (`crate::fake_seat`).
    if crate::fake_seat::on() {
        return crate::fake_seat::viewer();
    }
    // TESTING ONLY (`mpfakeroom=S`): the fake room's member, signed in
    // (`crate::fake_room`).
    if crate::fake_room::on() {
        return crate::fake_room::you();
    }
    KEPT.with(|k| {
        k.online_or(|| {
            let online = Online::new(
                Box::new(WebHttp::default()),
                OnlineConfig {
                    platform: Platform::Web,
                    site: site(),
                },
            )
            .with_client_kind(Rc::new(client_kind))
            .shared();
            follow_visibility(&online);
            online
        })
    })
}

/// What kind of client this page is, for a room's usage report
/// (`ddi_room::client_stats`; sent only where Settings' Send usage
/// statistics is on): the browser's User-Agent, touch points and screen
/// read here into the report's fixed lists, never sent as such (touch the
/// web's alone: the app's report says nothing of a touch screen).
pub(crate) fn client_kind() -> ddi_room::client_stats::ClientKind {
    let window = web_sys::window();
    let navigator = window.as_ref().map(|w| w.navigator());
    let agent = navigator
        .as_ref()
        .and_then(|n| n.user_agent().ok())
        .unwrap_or_default();
    let touch = navigator
        .as_ref()
        .map_or(0, |n| n.max_touch_points().max(0) as u32);
    let short = window
        .as_ref()
        .and_then(|w| w.screen().ok())
        .and_then(|s| Some(s.width().ok()?.min(s.height().ok()?)))
        .map_or(0.0, f64::from);
    let (system, form) = ddi_room::client_stats::web_device(&agent, touch, short);
    let gpu = crate::web::screen::gpu_word();
    ddi_room::client_stats::ClientKind {
        app: "web",
        system,
        form,
        gpu,
        touch: Some(if touch > 0 { "yes" } else { "no" }),
        build: env!("CARGO_PKG_VERSION"),
    }
}

/// The page's visibility handed to the online state as it changes (how
/// long a room's socket lived hidden, for its usage report).
fn follow_visibility(online: &SharedOnline) {
    let hidden = || {
        web_sys::window()
            .and_then(|w| w.document())
            .is_some_and(|d| d.hidden())
    };
    online.borrow_mut().set_hidden(hidden(), now_ms());
    let Some(document) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    let weak = Rc::downgrade(online);
    let listener = gloo::events::EventListener::new(&document, "visibilitychange", move |_| {
        if let Some(online) = weak.upgrade() {
            online.borrow_mut().set_hidden(hidden(), now_ms());
        }
    });
    // For the page's life, as the online state is.
    listener.forget();
}

fn dest_text(dest: &Dest) -> String {
    match dest {
        Dest::Home => "home".into(),
        Dest::Create => "create".into(),
        Dest::Join(invite) => format!("join:{invite}"),
        Dest::Audience(link) => format!("audience:{link}"),
        Dest::Room(id) => format!("room:{id}"),
    }
}

fn dest_of(text: &str) -> Option<Dest> {
    Some(match text.split_once(':') {
        None if text == "home" => Dest::Home,
        None if text == "create" => Dest::Create,
        Some(("join", invite)) => Dest::Join(invite.into()),
        Some(("audience", link)) => Dest::Audience(link.into()),
        Some(("room", id)) => Dest::Room(id.into()),
        _ => return None,
    })
}

/// The page left for the server's sign-in: what it was for, kept.
pub(crate) fn leave_for_sign_in(path: &str) {
    let dest = match current().borrow().sign_in_state() {
        SignIn::Completing { dest } => Some(dest.clone()),
        _ => None,
    };
    if let Some(dest) = dest {
        let _ = storage::set(Area::Session, AFTER, &dest_text(&dest));
    }
    let url = format!("{}{path}", crate::share::base());
    if let Some(w) = web_sys::window() {
        let _ = w.location().assign(&url);
    }
}

/// A multiplayer route opened: if the page came back from signing in,
/// on to what it was for (or the cancel said); `canceled` from the
/// route's `signin=canceled`.
pub(crate) fn arrived(canceled: bool) {
    let Some(after) = storage::get(Area::Session, AFTER) else {
        if canceled {
            current().borrow_mut().sign_in_canceled(Dest::Home);
        }
        return;
    };
    storage::remove(Area::Session, AFTER);
    let dest = dest_of(&after).unwrap_or(Dest::Home);
    let online = current();
    let mut o = online.borrow_mut();
    if canceled {
        o.sign_in_canceled(dest);
    } else {
        o.returned(dest);
    }
}

/// A fresh client id for this tab's session (the server keeps each one's
/// last sequence number; not a secret: the server ties it to the person).
fn client_id() -> ClientId {
    let a = (js_sys::Math::random() * 4_294_967_296.0) as u64;
    let b = (js_sys::Math::random() * 4_294_967_296.0) as u64;
    ClientId::new(format!("web-{:016x}", (a << 32) | b))
}

/// Online room `id`'s client, made (and joined) at first.
pub(crate) fn room(id: &str) -> SharedRoom {
    // (Another room kept is left: its songs on this device deleted,
    // `Kept::with_on_left`.)
    let room = KEPT.with(|k| {
        k.room_or(id, || {
            // TESTING ONLY: the fake room in the page (`crate::fake_room`).
            if crate::fake_room::on() && id == crate::fake_seat::ROOM {
                return crate::fake_room::member();
            }
            Rc::new(RefCell::new(RoomClient::online(
                current(),
                id,
                Box::new(WebSocketTransport::default()),
                client_id(),
                now_ms(),
            )))
        })
    });
    // Another room left on the way is told (its socket may be down).
    drive_leaving();
    // Its songs downloaded ahead are kept in the room's area
    // (`crate::room_store`), one a room.
    if let Ok(r) = room.try_borrow()
        && r.is_online()
    {
        crate::room_store::open(&r.store());
    }
    room
}

/// The songs room `room` downloaded on this device deleted (stage 2 of
/// the room's song list).
fn forget_store_of(room: &SharedRoom) {
    if let Ok(r) = room.try_borrow()
        && r.is_online()
    {
        crate::room_store::forget_store(&r.store());
    }
}

/// The online room kept for the session, if any.
pub(crate) fn kept_room() -> Option<SharedRoom> {
    KEPT.with(Kept::room)
}

/// The online room kept's id, if any.
pub(crate) fn kept_room_id() -> Option<String> {
    KEPT.with(Kept::room_id)
}

/// Leave room: forgotten (its socket closed once the room answered), and
/// with it the stage handed over from it (`crate::room::forget_playing`),
/// so that nothing keeps its client alive.
pub(crate) fn discard() {
    if let Some(room) = KEPT.with(Kept::discard_room) {
        crate::room::forget_playing(&room);
    }
    drive_leaving();
}

/// The server over `fetch` (its cookie sent as the page's own origin's).
#[derive(Default)]
struct WebHttp {
    answers: Rc<RefCell<Vec<(u64, ApiResponse)>>>,
}

impl Http for WebHttp {
    fn start(&mut self, id: u64, request: ApiRequest) {
        let answers = self.answers.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let response = send(&request).await;
            answers.borrow_mut().push((id, response));
            // A hidden page draws no frame to take it (a ticket, a grant).
            crate::room::wake_hidden(false);
        });
    }

    fn poll(&mut self) -> Vec<(u64, ApiResponse)> {
        std::mem::take(&mut *self.answers.borrow_mut())
    }
}

pub(crate) async fn send(request: &ApiRequest) -> ApiResponse {
    use gloo::net::http::Request;
    let url = format!("{}{}", crate::share::base(), request.path);
    let builder = match request.method {
        Method::Get => Request::get(&url),
        Method::Post => Request::post(&url),
        Method::Delete => Request::delete(&url),
    };
    let built = match &request.body {
        Some(body) => builder
            .header("content-type", "application/json")
            .body(body.clone()),
        None => builder.build(),
    };
    let Ok(req) = built else {
        return ApiResponse::unreachable();
    };
    match req.send().await {
        Ok(r) => ApiResponse {
            status: r.status(),
            body: r.text().await.unwrap_or_default(),
            session: None,
        },
        Err(e) => {
            ddi_log::warn!(
                target: "ddi::online",
                method = request.method.as_str(),
                path = %ddi_session::said::api_path(&request.path),
                error = %ddi_session::said::js_error(&e.to_string()),
                "the server was not reached"
            );
            ApiResponse::unreachable()
        }
    }
}

/// A room's socket: the browser's `WebSocket` on
/// `<api>/sockets/<id>/ws?ticket=` (`ws:` or `wss:` as the API's scheme),
/// text both ways and binary (live play's batches and frames) as
/// `ArrayBuffer`s.
#[derive(Default)]
struct WebSocketTransport {
    /// An audience seat's socket (`/sockets/<id>/audience/ws`), not a
    /// member's.
    audience: bool,
    socket: Option<Socket>,
    /// Bumped with each socket: an earlier one's events are not reported.
    generation: Rc<RefCell<u64>>,
    events: Rc<RefCell<VecDeque<TransportEvent>>>,
}

struct Socket {
    ws: web_sys::WebSocket,
    _open: Closure<dyn FnMut(web_sys::Event)>,
    _message: Closure<dyn FnMut(web_sys::MessageEvent)>,
    _close: Closure<dyn FnMut(web_sys::CloseEvent)>,
}

impl Drop for Socket {
    fn drop(&mut self) {
        self.ws.set_onopen(None);
        self.ws.set_onmessage(None);
        self.ws.set_onclose(None);
        let _ = self.ws.close();
    }
}

impl Transport for WebSocketTransport {
    fn open(&mut self, room: &RoomId, ticket: &str) {
        self.socket = None;
        *self.generation.borrow_mut() += 1;
        let generation = *self.generation.borrow();
        let ws = match web_sys::WebSocket::new(&ddi_ui::state::online::api::socket_url(
            &crate::share::base(),
            room.as_str(),
            ticket,
            self.audience,
        )) {
            Ok(ws) => ws,
            Err(_) => {
                self.events
                    .borrow_mut()
                    .push_back(TransportEvent::Closed { code: 1006 });
                return;
            }
        };
        let current = {
            let g = self.generation.clone();
            move || *g.borrow() == generation
        };
        let (events, now) = (self.events.clone(), current.clone());
        let open = Closure::<dyn FnMut(web_sys::Event)>::new(move |_| {
            if now() {
                events.borrow_mut().push_back(TransportEvent::Opened);
                crate::room::wake_hidden(false);
            }
        });
        let (events, now) = (self.events.clone(), current.clone());
        let message =
            Closure::<dyn FnMut(web_sys::MessageEvent)>::new(move |e: web_sys::MessageEvent| {
                if !now() {
                    return;
                }
                let data = e.data();
                if let Some(text) = data.as_string() {
                    events.borrow_mut().push_back(TransportEvent::Text(text));
                } else if let Some(buffer) = data.dyn_ref::<js_sys::ArrayBuffer>() {
                    // Live play's frames (`ddi_room::live::wire`).
                    let bytes = js_sys::Uint8Array::new(buffer).to_vec();
                    events.borrow_mut().push_back(TransportEvent::Binary(bytes));
                }
                // A hidden page draws no frame to read it.
                crate::room::wake_hidden(false);
            });
        let (events, now) = (self.events.clone(), current);
        let close =
            Closure::<dyn FnMut(web_sys::CloseEvent)>::new(move |e: web_sys::CloseEvent| {
                if now() {
                    events
                        .borrow_mut()
                        .push_back(TransportEvent::Closed { code: e.code() });
                    crate::room::wake_hidden(true);
                }
            });
        // Binary messages as `ArrayBuffer`s, read at once (not `Blob`s).
        ws.set_binary_type(web_sys::BinaryType::Arraybuffer);
        ws.set_onopen(Some(open.as_ref().unchecked_ref()));
        ws.set_onmessage(Some(message.as_ref().unchecked_ref()));
        ws.set_onclose(Some(close.as_ref().unchecked_ref()));
        self.socket = Some(Socket {
            ws,
            _open: open,
            _message: message,
            _close: close,
        });
    }

    fn send(&mut self, text: String) {
        if let Some(s) = &self.socket
            && s.ws.ready_state() == web_sys::WebSocket::OPEN
        {
            let _ = s.ws.send_with_str(&text);
        }
    }

    fn send_binary(&mut self, bytes: Vec<u8>) {
        if let Some(s) = &self.socket
            && s.ws.ready_state() == web_sys::WebSocket::OPEN
        {
            let _ = s.ws.send_with_u8_array(&bytes);
        }
    }

    fn binary(&self) -> bool {
        true
    }

    fn close(&mut self) {
        *self.generation.borrow_mut() += 1;
        self.socket = None;
    }

    fn poll(&mut self) -> Vec<TransportEvent> {
        self.events.borrow_mut().drain(..).collect()
    }
}
