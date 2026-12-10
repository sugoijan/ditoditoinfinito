//! The private server's sign-in and room routes as the game calls them
//! (`../ddi-server`'s README, "Sign-in with Twitch" and "Rooms"): each
//! request built here, each answer read here, the shells only carrying
//! them (the web's `fetch` with the session's cookie, desktop's HTTP on a
//! thread with the session as a bearer). Sans-IO, natively tested.

use ddi_library::share::percent_encode;
use ddi_room::{Intent, ParticipantId, Participation, PhaseKind};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Delete,
}

impl Method {
    pub fn as_str(self) -> &'static str {
        match self {
            Method::Get => "GET",
            Method::Post => "POST",
            Method::Delete => "DELETE",
        }
    }
}

/// One request to the server, its path after the API's base.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApiRequest {
    pub method: Method,
    /// `/me`, `/rooms`, … (the shell puts the base in front).
    pub path: String,
    /// A JSON body.
    pub body: Option<String>,
    /// `Authorization: Bearer <session>` (desktop; the web's session is
    /// its cookie).
    pub bearer: Option<String>,
    /// `Authorization: Poll <secret>` (desktop's sign-in attempt).
    pub poll: Option<String>,
}

impl ApiRequest {
    fn new(method: Method, path: impl Into<String>) -> Self {
        Self {
            method,
            path: path.into(),
            body: None,
            bearer: None,
            poll: None,
        }
    }

    fn json(mut self, body: serde_json::Value) -> Self {
        self.body = Some(body.to_string());
        self
    }

    /// Long-polled requests (desktop's attempt) wait this long at most on
    /// the server; a shell's timeout must be longer.
    pub fn long(&self) -> bool {
        self.poll.is_some() && self.method == Method::Get
    }
}

/// The server's answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApiResponse {
    /// `0`: no answer came (the network, a refused connection).
    pub status: u16,
    pub body: String,
    /// A re-signed session (`x-ddi-session`), for desktop to keep.
    pub session: Option<String>,
}

impl ApiResponse {
    pub fn unreachable() -> Self {
        Self {
            status: 0,
            body: String::new(),
            session: None,
        }
    }
}

/// A refusal: the status and the server's code (`{"error": code}`), or
/// `unreachable` with status 0.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub status: u16,
    pub code: String,
}

impl Problem {
    pub fn unreachable() -> Self {
        Self {
            status: 0,
            code: "unreachable".into(),
        }
    }

    pub fn signed_out(&self) -> bool {
        self.status == 401
    }

    /// The link or the server, not the request: worth asking again
    /// shortly.
    pub fn transient(&self) -> bool {
        self.status == 0 || self.status >= 500
    }
}

#[derive(Deserialize)]
struct ErrorDoc {
    error: String,
}

/// The answer as `T`, or why not.
pub fn read<T: serde::de::DeserializeOwned>(r: &ApiResponse) -> Result<T, Problem> {
    if r.status == 0 {
        return Err(Problem::unreachable());
    }
    if !(200..300).contains(&r.status) {
        let code = serde_json::from_str::<ErrorDoc>(&r.body)
            .map(|e| e.error)
            .unwrap_or_else(|_| format!("http_{}", r.status));
        return Err(Problem {
            status: r.status,
            code,
        });
    }
    serde_json::from_str(&r.body).map_err(|_| Problem {
        status: r.status,
        code: "unreadable_answer".into(),
    })
}

/// An answer that says its authority's room model revision.
pub trait Revised {
    fn model(&self) -> Option<u32>;
}

impl Revised for Joined {
    fn model(&self) -> Option<u32> {
        self.model
    }
}

impl Revised for AudienceTicketDoc {
    fn model(&self) -> Option<u32> {
        self.model
    }
}

impl Revised for TicketDoc {
    fn model(&self) -> Option<u32> {
        self.model
    }
}

/// [`read`] of an answer from a room's authority, refused as
/// [`ddi_room::SERVER_BEHIND`] where that authority's room model is older
/// than this client's or unsaid (round R2: the check both ways; "the
/// server is being updated").
pub fn read_current<T: serde::de::DeserializeOwned + Revised>(r: &ApiResponse) -> Result<T, Problem> {
    let t = read::<T>(r).inspect_err(|p| crate::state::room::records::model(&p.code, p.status))?;
    if ddi_room::check_authority(t.model()) {
        Ok(t)
    } else {
        crate::state::room::records::model(ddi_room::SERVER_BEHIND, r.status);
        Err(Problem {
            status: r.status,
            code: ddi_room::SERVER_BEHIND.into(),
        })
    }
}

/// A success with no body to read.
pub fn done(r: &ApiResponse) -> Result<(), Problem> {
    match read::<serde_json::Value>(r) {
        Ok(_) => Ok(()),
        Err(p) if p.code == "unreadable_answer" => Ok(()),
        Err(p) => Err(p),
    }
}

/// Who is signed in (`GET /me`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Me {
    pub player_id: String,
    #[serde(default)]
    pub login: String,
    pub display_name: String,
    #[serde(default)]
    pub admin: bool,
    #[serde(default)]
    pub expires_at_ms: i64,
    /// What the person's Twitch access lets the game turn on (round TW1,
    /// `docs/plans/multiplayer-twitch.md` A): none from a server before it.
    #[serde(default)]
    pub twitch: TwitchAccess,
}

/// The person's Twitch access as `/me` says it: the features it grants
/// (`bans`, `blocks`, `chat`), whose account, and once that Twitch ended
/// it (A3). The game never holds a Twitch token.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TwitchAccess {
    #[serde(default, deserialize_with = "null_as_default")]
    pub features: Vec<String>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub login: Option<String>,
    #[serde(default)]
    pub ended: bool,
}

impl Me {
    /// The person's own Twitch channel, as the live chat reads it: its
    /// user id (from the player's: `twitch:<id>`, or a development
    /// sign-in's `dev:<n>` as `dev-<n>`) and its login (their Twitch
    /// account's, else theirs); none for one signed in without a Twitch
    /// account (a bot).
    pub fn own_channel(&self) -> Option<(String, String)> {
        let id = self
            .player_id
            .strip_prefix("twitch:")
            .map(str::to_string)
            .or_else(|| self.player_id.strip_prefix("dev:").map(|n| format!("dev-{n}")))?;
        let login = self.twitch.login.clone().unwrap_or_else(|| self.login.clone());
        Some((id, login))
    }
}

impl TwitchAccess {
    /// Whether the access grants `feature` (`bans`, `blocks`, `chat`).
    pub fn has(&self, feature: &str) -> bool {
        self.features.iter().any(|f| f == feature)
    }
}

fn null_as_default<'de, D, T>(d: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Default + serde::Deserialize<'de>,
{
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}

/// The features (`TwitchAccess::features`' words) a room's Twitch setting
/// needs of the host's access: the mirror's alone since round RD (the
/// room's chat asks nothing of the host: each device reads the channel
/// with its own person's access, `chat` on that device).
pub fn twitch_needs(mirror: ddi_room::TwitchMirror, _chat: ddi_room::TwitchChat) -> Vec<&'static str> {
    crate::state::twitch::host_feature(mirror).into_iter().collect()
}

/// `POST /rooms/<id>/twitch` (round TW1): the room's Twitch setting with
/// the person's own lists and channel; `409 scope_missing` with `need`
/// where their Twitch access must be connected for it first.
pub fn room_twitch(
    room: &str,
    mirror: ddi_room::TwitchMirror,
    chat: ddi_room::TwitchChat,
) -> ApiRequest {
    ApiRequest::new(Method::Post, format!("/rooms/{room}/twitch"))
        .json(serde_json::json!({ "mirror": mirror, "chat": chat }))
}

/// `POST /rooms/<id>/recheck {user_id}` (round RT): the room's chat told
/// this device that the person with Twitch user id `user_id` had their
/// messages cleared in the room's channel (a ban or a timeout); the room
/// asks the lists of the one who set its mirror itself and removes them
/// only where Twitch lists them. Its answer changes nothing here (the
/// room says a removal as any other); a server that predates it answers
/// `404`.
pub fn recheck(room: &str, user_id: &str) -> ApiRequest {
    ApiRequest::new(Method::Post, format!("/rooms/{room}/recheck"))
        .json(serde_json::json!({ "user_id": user_id }))
}

/// `POST /auth/twitch/disconnect` (Options → Data and privacy's Disconnect).
pub fn twitch_disconnect() -> ApiRequest {
    ApiRequest::new(Method::Post, "/auth/twitch/disconnect")
}

/// A room made (`POST /rooms`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Created {
    pub room_id: String,
    pub invite: String,
    /// Round RD: the Twitch setting the room was made with, as far as the
    /// maker's access granted the one asked; none from a server that
    /// predates it (the room then starts with it off).
    #[serde(default)]
    pub twitch: Option<crate::state::twitch::HostTwitch>,
}

/// Whether a newcomer could enter now, as an invite's preview says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Admission {
    Open,
    /// A match runs: entry waits for the next.
    NextMatch,
    /// A match runs that seats newcomers for its next song not begun
    /// (room model revision 15, joining during a match).
    NextStage,
    Closed,
    Full,
}

/// Which of a room's links a link is: the room's own, the watch-only
/// link (joined to watch, held to it until the owner lets them play) or
/// the audience link (watched with the audience, counted and not listed,
/// never a member: `docs/plans/multiplayer-audience.md`). A server that
/// predates the others has only the first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InviteKind {
    #[default]
    Play,
    Watch,
    Audience,
}

/// What an invite shows before signing in (`GET /invites/<invite>`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Preview {
    pub room_id: String,
    pub room_name: String,
    pub host_display_name: String,
    /// The host is a bot (`bot:<name>`, M7d): shown labeled.
    #[serde(default)]
    pub host_bot: bool,
    pub phase: PhaseKind,
    pub admission: Admission,
    /// Every player's place is taken: joining (`open` or `next_match`)
    /// is to watch (`ddi_room::RoomState::players_full`). Absent from a
    /// server that predates it, which refused such a join as `full`.
    #[serde(default)]
    pub players_full: bool,
    /// Which invite this is (absent from a server that predates the
    /// watch-only link: the room's own).
    #[serde(default)]
    pub kind: InviteKind,
    #[serde(default)]
    pub members: usize,
    #[serde(default)]
    pub expires_at_ms: i64,
    /// The room offers its audience by this link: an audience link's
    /// preview, or the room's own links at its member bound ("The room is
    /// full: you can watch as the audience."). Absent from a server
    /// without an audience.
    #[serde(default)]
    pub audience: bool,
    /// How many watch with the audience, where the server says.
    #[serde(default)]
    pub audience_count: Option<u32>,
}

/// A join refused at the member bound, where the room offers its
/// audience instead (`{"error":"room_full","audience":true}`).
#[derive(Deserialize)]
struct AudienceOffer {
    #[serde(default)]
    audience: bool,
}

/// Whether a refusal's answer offers the room's audience (a member join
/// at the member bound on a server with an audience).
pub fn offers_audience(r: &ApiResponse) -> bool {
    !(200..300).contains(&r.status)
        && serde_json::from_str::<AudienceOffer>(&r.body).is_ok_and(|o| o.audience)
}

/// An audience seat's ticket (`POST /rooms/<id>/audience`): for a socket
/// on the relay it names, once, within a minute.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct AudienceTicketDoc {
    pub ticket: String,
    #[serde(default)]
    pub relay: u32,
    #[serde(default)]
    pub expires_at_ms: i64,    /// The authority's room model revision (none from a server before
    /// revision 9): one older than this client's is refused here
    /// ([`ddi_room::check_authority`]).
    #[serde(default)]
    pub model: Option<u32>,
}

/// A join's answer (`POST /rooms/<id>/join`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Joined {
    pub room_id: String,
    pub participant: ParticipantId,
    pub intent: Intent,
    pub participation: Participation,
    #[serde(default)]
    pub already: bool,    /// The authority's room model revision (none from a server before
    /// revision 9): one older than this client's is refused here
    /// ([`ddi_room::check_authority`]).
    #[serde(default)]
    pub model: Option<u32>,
}

/// A room's summary for a member (`GET /rooms/<id>`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Summary {
    pub room_id: String,
    pub name: String,
    #[serde(default)]
    pub participant: Option<ParticipantId>,
}

/// A socket's ticket (`POST /rooms/<id>/ticket`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct TicketDoc {
    pub ticket: String,    /// The authority's room model revision (none from a server before
    /// revision 9): one older than this client's is refused here
    /// ([`ddi_room::check_authority`]).
    #[serde(default)]
    pub model: Option<u32>,
}

/// The room's invite for its operators (`GET` or `POST
/// /rooms/<id>/invite`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct InviteDoc {
    pub invite: String,
    /// The room's watch-only link's invite, from a server that makes one.
    #[serde(default)]
    pub watch_invite: Option<String>,
    /// The room's audience link's invite, from a server whose room has an
    /// audience.
    #[serde(default)]
    pub audience_invite: Option<String>,
    #[serde(default)]
    pub expires_at_ms: i64,
}

/// Desktop's sign-in attempt (`POST /auth/attempts`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct AttemptDoc {
    pub attempt_id: String,
    pub poll_secret: String,
    pub open_url: String,
    /// The code the person types in the page `open_url` opens (since
    /// 2026-11-15: nothing goes to Twitch without it), shown grouped
    /// ([`grouped_code`]). None from a server that predates it.
    #[serde(default)]
    pub user_code: Option<String>,
    #[serde(default)]
    pub expires_at_ms: i64,
}

/// An attempt's code as the desktop shows it: `ABC-DEF`.
pub fn grouped_code(code: &str) -> String {
    let split = code.char_indices().nth(3).map_or(code.len(), |(i, _)| i);
    let (a, b) = code.split_at(split);
    if b.is_empty() {
        a.to_string()
    } else {
        format!("{a}-{b}")
    }
}

/// Why a poll answers `canceled` where the server ended the attempt:
/// too many wrong codes were typed in the page.
pub const TOO_MANY_CODES: &str = "too_many_codes";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttemptStatus {
    Pending,
    Done,
    Claimed,
    Canceled,
    Expired,
}

/// An attempt polled (`GET /auth/attempts/<id>`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct AttemptPoll {
    pub status: AttemptStatus,
    #[serde(default)]
    pub session_token: Option<String>,
    /// Why it was canceled, where the server ended it ([`TOO_MANY_CODES`]).
    #[serde(default)]
    pub reason: Option<String>,
}

pub fn me() -> ApiRequest {
    ApiRequest::new(Method::Get, "/me")
}

pub fn logout() -> ApiRequest {
    ApiRequest::new(Method::Post, "/auth/logout")
}

/// The web's sign-in, a page to go to (not fetched): Twitch, then back to
/// the game at `route` (`/mp`, `/mp/join/<invite>`, `/mp/room/<id>`).
pub fn login_path(route: &str) -> String {
    format!("/auth/twitch/login?return={}", percent_encode(route))
}

/// [`login_path`] asking Twitch again for the permissions `keep` (round
/// TB, `crate::state::twitch::kept_features`) in the sign-in's own step.
pub fn login_path_keeping(route: &str, keep: &[&str]) -> String {
    login_path_for(route, keep, None)
}

/// [`login_path_keeping`] for a sign-in that says what it is for (round
/// RD, `purpose`: `host` from making a private room,
/// `crate::state::twitch::host_purpose`), which the server reads as one of
/// its fixed sets of permissions.
pub fn login_path_for(route: &str, keep: &[&str], purpose: Option<&str>) -> String {
    let mut path = login_path(route);
    if !keep.is_empty() {
        path = format!("{path}&keep={}", percent_encode(&keep.join(",")));
    }
    if let Some(p) = purpose {
        path = format!("{path}&purpose={}", percent_encode(p));
    }
    path
}

/// The web's trip through Twitch for the person's Twitch access (round
/// TW1): `scopes` the features to connect (`bans,chat`), back to `route`.
pub fn connect_path(route: &str, scopes: &str) -> String {
    format!(
        "/auth/twitch/login?return={}&scopes={}",
        percent_encode(route),
        percent_encode(scopes)
    )
}

/// Desktop's attempt for the same (signed in: the session goes with it).
pub fn connect_attempt(route: &str, scopes: &str) -> ApiRequest {
    ApiRequest::new(Method::Post, "/auth/attempts").json(
        serde_json::json!({ "return": route, "shows_code": true, "scopes": scopes }),
    )
}

/// Desktop's attempt; `shows_code`: this build shows the attempt's code
/// (a server refuses a client that does not, `update_required`).
pub fn new_attempt(route: &str) -> ApiRequest {
    new_attempt_keeping(route, &[])
}

/// [`new_attempt`] asking Twitch again for the permissions `keep` (round
/// TB), as the web's [`login_path_keeping`].
pub fn new_attempt_keeping(route: &str, keep: &[&str]) -> ApiRequest {
    new_attempt_for(route, keep, None)
}

/// [`new_attempt_keeping`] for a sign-in that says what it is for (round
/// RD), as the web's [`login_path_for`].
pub fn new_attempt_for(route: &str, keep: &[&str], purpose: Option<&str>) -> ApiRequest {
    let mut body = serde_json::json!({ "return": route, "shows_code": true });
    if !keep.is_empty() {
        body["keep"] = keep.join(",").into();
    }
    if let Some(p) = purpose {
        body["purpose"] = p.into();
    }
    ApiRequest::new(Method::Post, "/auth/attempts").json(body)
}

pub fn poll_attempt(id: &str, secret: &str) -> ApiRequest {
    ApiRequest {
        poll: Some(secret.into()),
        ..ApiRequest::new(Method::Get, format!("/auth/attempts/{id}"))
    }
}

pub fn cancel_attempt(id: &str, secret: &str) -> ApiRequest {
    ApiRequest {
        poll: Some(secret.into()),
        ..ApiRequest::new(Method::Delete, format!("/auth/attempts/{id}"))
    }
}

/// `POST /rooms`; `twitch` (round RD): the Twitch setting the room is to
/// start with, which the server makes only as far as the maker's access
/// grants it (a server that predates it ignores it).
pub fn create_room(name: Option<&str>, twitch: Option<crate::state::twitch::HostTwitch>) -> ApiRequest {
    let mut body = serde_json::json!({ "name": name });
    if let Some(t) = twitch {
        body["twitch"] = serde_json::json!({ "mirror": t.mirror, "chat": t.chat });
    }
    ApiRequest::new(Method::Post, "/rooms").json(body)
}

pub fn preview(invite: &str) -> ApiRequest {
    ApiRequest::new(Method::Get, format!("/invites/{}", percent_encode(invite)))
}

/// The room model this build speaks (`ddi_room::ROOM_MODEL_REVISION`),
/// said where the authority first hears from it: the join's, the
/// ticket's and the audience join's bodies (`model`). An authority whose
/// model is newer refuses it (`update_required`).
fn model() -> u32 {
    ddi_room::ROOM_MODEL_REVISION
}

pub fn join(room: &str, invite: Option<&str>) -> ApiRequest {
    ApiRequest::new(Method::Post, format!("/rooms/{room}/join")).json(
        serde_json::json!({ "invite": invite, "intent": "play", "model": model() }),
    )
}

pub fn summary(room: &str) -> ApiRequest {
    ApiRequest::new(Method::Get, format!("/rooms/{room}"))
}

pub fn ticket(room: &str) -> ApiRequest {
    ApiRequest::new(Method::Post, format!("/rooms/{room}/ticket"))
        .json(serde_json::json!({ "model": model() }))
}

pub fn invite(room: &str) -> ApiRequest {
    ApiRequest::new(Method::Get, format!("/rooms/{room}/invite"))
}

pub fn rotate_invite(room: &str) -> ApiRequest {
    ApiRequest::new(Method::Post, format!("/rooms/{room}/invite"))
        .json(serde_json::json!({ "rotate": true }))
}

/// An upload grant for stage `stage`'s song (M5d): the room's operators
/// get one (`ddi_share_protocol::GrantAnswer`), or the share the room
/// made of the same content before.
pub fn grant(room: &str, stage: u64) -> ApiRequest {
    ApiRequest::new(Method::Post, format!("/rooms/{room}/grant"))
        .json(serde_json::json!({ "stage": stage }))
}

/// An upload grant for entry `song` of the room's song list (room model
/// revision 17): its adder's, while its upload is not done.
pub fn song_grant(room: &str, song: u64) -> ApiRequest {
    ApiRequest::new(Method::Post, format!("/rooms/{room}/songs/grant"))
        .json(serde_json::json!({ "song": song }))
}

/// The socket's path for a ticket (`/sockets/<id>/ws?ticket=`).
pub fn socket_path(room: &str, ticket: &str) -> String {
    format!("/sockets/{room}/ws?ticket={}", percent_encode(ticket))
}

/// A seat in room `room`'s audience by `link` (the audience link, or the
/// room's own links where it offers its audience at its member bound):
/// signed in or not (a session, where there is one, seats the person as
/// themselves; without, the server seats the connecting network's
/// anonymous mark); a ticket ([`AudienceTicketDoc`]) or the refusal
/// (`ddi_room::audience::AudienceRefusal`'s code).
pub fn audience_join(room: &str, link: &str) -> ApiRequest {
    ApiRequest::new(Method::Post, format!("/rooms/{room}/audience"))
        .json(serde_json::json!({ "invite": link, "model": model() }))
}

/// The wording key of `too_many_seats` for someone watching without
/// signing in ([`worded_for`]): the client's own, never a server's code.
pub const TOO_MANY_ON_NETWORK: &str = "too_many_seats_network";

/// An audience join's refusal as this person is to read it: someone not
/// signed in is seated anonymously, by network, so `too_many_seats` means
/// the network's eight ([`TOO_MANY_ON_NETWORK`]), not "two devices".
pub fn worded_for(mut p: Problem, signed_in: bool) -> Problem {
    if !signed_in && p.code == ddi_room::audience::AudienceRefusal::TooManySeats.code() {
        p.code = TOO_MANY_ON_NETWORK.into();
    }
    // Too many joins just now: a network's where not signed in, the
    // account's own where signed in (round D1).
    if signed_in && p.code == ddi_room::audience::AudienceRefusal::Busy.code() {
        p.code = BUSY_ACCOUNT.into();
    }
    p
}

/// The wording key of `audience_busy` for someone signed in
/// ([`worded_for`]): the client's own, never a server's code.
pub const BUSY_ACCOUNT: &str = "audience_busy_account";

/// An audience seat's socket's path for a ticket
/// (`/sockets/<id>/audience/ws?ticket=`).
pub fn audience_socket_path(room: &str, ticket: &str) -> String {
    format!("/sockets/{room}/audience/ws?ticket={}", percent_encode(ticket))
}

/// A room's socket's address on the server at `base` (`…/api`, a
/// trailing `/` dropped; `http:` and `https:` become `ws:` and `wss:`)
/// for a ticket: a member's ([`socket_path`]) or an audience seat's
/// ([`audience_socket_path`]).
pub fn socket_url(base: &str, room: &str, ticket: &str, audience: bool) -> String {
    let base = base.trim_end_matches('/');
    let base = if let Some(rest) = base.strip_prefix("https://") {
        format!("wss://{rest}")
    } else if let Some(rest) = base.strip_prefix("http://") {
        format!("ws://{rest}")
    } else {
        base.to_string()
    };
    let path = if audience {
        audience_socket_path(room, ticket)
    } else {
        socket_path(room, ticket)
    };
    format!("{base}{path}")
}

/// A room id: 10 characters of `[0-9A-Za-z]`.
pub fn valid_room_id(id: &str) -> bool {
    id.len() == 10 && id.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// An invite: `<room id>.<secret>`, the secret 22 characters of
/// `[0-9A-Za-z]`.
pub fn valid_invite(token: &str) -> bool {
    token.split_once('.').is_some_and(|(room, secret)| {
        valid_room_id(room)
            && secret.len() == 22
            && secret.bytes().all(|b| b.is_ascii_alphanumeric())
    })
}

/// The invite in what was pasted or given: a link
/// (`…#/mp/join/<invite>?…`) or the invite itself.
pub fn invite_in(text: &str) -> Option<String> {
    let text = text.trim();
    let token = match text
        .split_once("/mp/join/")
        .or_else(|| text.split_once("/mp/audience/"))
    {
        Some((_, rest)) => rest.split(['?', '&', '#', '/']).next().unwrap_or(""),
        None => text,
    };
    valid_invite(token).then(|| token.to_string())
}

/// Whether `text` is a room's page address (`…#/mp/room/<id>`), which
/// admits nobody (feedback round AA: shared in an invite link's place).
pub fn room_address(text: &str) -> bool {
    text.trim()
        .split_once("/mp/room/")
        .is_some_and(|(_, id)| !id.is_empty())
}

/// The room id of an invite.
pub fn room_of(invite: &str) -> Option<&str> {
    invite.split_once('.').map(|(room, _)| room)
}

/// The link that opens an invite in the game on the web: `site` (the
/// game's page, ending in `/`) at `#/mp/join/<invite>`. (Links made
/// before multiplayer came out from behind its switch carry `?mp=1`,
/// which every build still reads, [`invite_in`].)
pub fn invite_link(site: &str, invite: &str) -> String {
    let site = site.trim_end_matches('#');
    let site = if site.ends_with('/') {
        site.to_string()
    } else {
        format!("{site}/")
    };
    format!("{site}#/mp/join/{invite}")
}

/// The link that opens a room's audience link in the game on the web:
/// `site` at `#/mp/audience/<link>`.
pub fn audience_link(site: &str, link: &str) -> String {
    invite_link(site, link).replace("#/mp/join/", "#/mp/audience/")
}

#[cfg(test)]
mod tests {
    use super::*;

    const INVITE: &str = "Room000001.abcdefghijABCDEFGHIJ01";

    /// The paths' parts percent-encoded byte for byte, RFC 3986's
    /// unreserved characters kept (pinned before the encoding became
    /// the share protocol's own).
    #[test]
    fn the_paths_parts_are_percent_encoded() {
        assert_eq!(
            login_path("/mp/join/Room000001.x?y=1&z=a b"),
            "/auth/twitch/login?return=%2Fmp%2Fjoin%2FRoom000001.x%3Fy%3D1%26z%3Da%20b"
        );
        assert_eq!(socket_path("R1", "t-_.~+/="), "/sockets/R1/ws?ticket=t-_.~%2B%2F%3D");
        assert_eq!(
            audience_socket_path("R1", "é☆\u{0}"),
            "/sockets/R1/audience/ws?ticket=%C3%A9%E2%98%86%00"
        );
        assert_eq!(preview("a/b c").path, "/invites/a%2Fb%20c");
        assert_eq!(
            socket_url("https://example.test/api/", "R1", "a+b", false),
            "wss://example.test/api/sockets/R1/ws?ticket=a%2Bb"
        );
        assert_eq!(
            socket_url("http://127.0.0.1:8787/api", "R1", "t", true),
            "ws://127.0.0.1:8787/api/sockets/R1/audience/ws?ticket=t"
        );
        assert_eq!(
            socket_url("ws://x/api", "R1", "t", false),
            "ws://x/api/sockets/R1/ws?ticket=t"
        );
    }

    #[test]
    fn invites_are_found_in_links_and_text() {
        assert!(valid_invite(INVITE));
        assert_eq!(invite_in(INVITE).as_deref(), Some(INVITE));
        let link = invite_link("https://sugoijan.dev/ditoditoinfinito/", INVITE);
        assert_eq!(
            link,
            "https://sugoijan.dev/ditoditoinfinito/#/mp/join/Room000001.abcdefghijABCDEFGHIJ01"
        );
        assert_eq!(invite_in(&link).as_deref(), Some(INVITE));
        // A link made while multiplayer was behind its switch.
        assert_eq!(invite_in(&format!("{link}?mp=1")).as_deref(), Some(INVITE));
        assert_eq!(invite_in(&format!("  {link}\n")).as_deref(), Some(INVITE));
        assert_eq!(invite_in("Room000001.short"), None);
        // A room's page address is no invite, and is told as what it is.
        let page = "https://example.com/ddi/#/mp/room/Room000001";
        assert_eq!(invite_in(page), None);
        assert!(room_address(page) && !room_address(&link) && !room_address(INVITE));
        assert_eq!(invite_in("https://example.com/#/mp/join/x.y"), None);
        assert_eq!(room_of(INVITE), Some("Room000001"));
        let aud = audience_link("https://sugoijan.dev/ditoditoinfinito/", INVITE);
        assert_eq!(
            aud,
            "https://sugoijan.dev/ditoditoinfinito/#/mp/audience/Room000001.abcdefghijABCDEFGHIJ01"
        );
        assert_eq!(invite_in(&aud).as_deref(), Some(INVITE));
        assert_eq!(
            invite_link("http://localhost:8080", INVITE),
            "http://localhost:8080/#/mp/join/Room000001.abcdefghijABCDEFGHIJ01"
        );
    }

    #[test]
    fn answers_and_refusals_are_read() {
        let ok = ApiResponse {
            status: 200,
            body: r#"{"player_id":"dev:alice","login":"alice","display_name":"Alice","admin":false,"expires_at_ms":5}"#.into(),
            session: None,
        };
        assert_eq!(read::<Me>(&ok).unwrap().display_name, "Alice");
        let refused = ApiResponse {
            status: 403,
            body: r#"{"error":"invite_rotated"}"#.into(),
            session: None,
        };
        assert_eq!(
            read::<Me>(&refused),
            Err(Problem {
                status: 403,
                code: "invite_rotated".into()
            })
        );
        let odd = ApiResponse {
            status: 502,
            body: "Bad gateway".into(),
            session: None,
        };
        assert_eq!(read::<Me>(&odd).unwrap_err().code, "http_502");
        assert_eq!(
            read::<Me>(&ApiResponse::unreachable()),
            Err(Problem::unreachable())
        );
        let preview = ApiResponse {
            status: 200,
            body: r#"{"room_id":"Room000001","room_name":"E2E","host_display_name":"Alice","phase":"stage","admission":"next_match","members":3,"expires_at_ms":9}"#.into(),
            session: None,
        };
        let p = read::<Preview>(&preview).unwrap();
        assert_eq!(
            (p.phase, p.admission),
            (PhaseKind::Stage, Admission::NextMatch)
        );
        let joined = ApiResponse {
            status: 200,
            body: r#"{"room_id":"Room000001","participant":4,"intent":"play","participation":"waiting_next_match","already":false}"#.into(),
            session: None,
        };
        assert_eq!(
            read::<Joined>(&joined).unwrap().participation,
            Participation::WaitingNextMatch
        );
        assert_eq!(
            login_path("/mp/join/a.b"),
            "/auth/twitch/login?return=%2Fmp%2Fjoin%2Fa.b"
        );
        assert_eq!(
            socket_path("Room000001", "a.b+c"),
            "/sockets/Room000001/ws?ticket=a.b%2Bc"
        );
        assert_eq!(
            audience_socket_path("Room000001", "a.b+c"),
            "/sockets/Room000001/audience/ws?ticket=a.b%2Bc"
        );
        // The member bound's offer, and an audience link's preview.
        let full = ApiResponse {
            status: 409,
            body: r#"{"error":"room_full","audience":true}"#.into(),
            session: None,
        };
        assert!(offers_audience(&full));
        assert_eq!(read::<Joined>(&full).unwrap_err().code, "room_full");
        let plain = ApiResponse {
            status: 409,
            body: r#"{"error":"room_full"}"#.into(),
            session: None,
        };
        assert!(!offers_audience(&plain));
        let p = read::<Preview>(&ApiResponse {
            status: 200,
            body: r#"{"room_id":"Room000001","room_name":"E2E","host_display_name":"Alice","phase":"stage","admission":"open","kind":"audience","members":3,"audience":true,"audience_count":132}"#.into(),
            session: None,
        })
        .unwrap();
        assert_eq!((p.kind, p.audience, p.audience_count), (InviteKind::Audience, true, Some(132)));
    }
}
