//! The multiplayer home, the join-by-link page and an invite's page with
//! online rooms (plan `multiplayer-prototype-progress`, M5c,
//! M7a). The home is a column of choices in the start menu's style
//! ([`super::online_home`]); the others are pages ([`PageScreen`]) made
//! from the [`Online`] state and made again as it changes. Join room
//! has a field for an invite link; an invite's page shows the room it is
//! for before signing in (its name, host, whether a newcomer can join
//! now) and joins it. Signing in on desktop waits on the page while the
//! system browser signs in.
//!
//! The shell carries the rest ([`OnlineCall`]): practice, a room made or
//! joined, the server's sign-in page on the web or the system browser on
//! desktop, an invite opened, Back.

use std::cell::RefCell;
use std::rc::Rc;

use ddi_l10n::UiText;
use ddi_l10n::msg::room as m;

use super::Env;
use super::code_plate::Copied;
use super::page::{
    Action, Block, FedPage, PageCall, PageDoc, PageFeed, PageModel, PageScreen, PageTitle,
};
use crate::screen::Cx;
use crate::state::online::api::{self, Admission, Preview, Problem};
use crate::state::online::{Account, Dest, Online, Redirect, SharedOnline, SignIn};

/// Which page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OnlinePage {
    /// The multiplayer home.
    Home,
    /// A field to paste an invite link into (pushed over the home).
    JoinLink,
    /// An invite's page.
    Invite(String),
}

/// What the pages ask of their shell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OnlineCall {
    /// CPU practice.
    Practice,
    /// A room made or joined: show it.
    EnterRoom(String),
    /// Go where signing in needs: the server's page (web) or the system
    /// browser (desktop).
    Redirect(Redirect),
    /// Open this invite's page (desktop's field).
    OpenInvite(String),
    /// A seat in a room's audience was given: watch it
    /// (plan `multiplayer-audience`), by `link`, its first
    /// socket's `ticket`.
    Watch { link: String, ticket: String },
    /// The audience's Watch was pressed (inside the press: the web makes
    /// the context its watched stages play their music on there, as
    /// browsers allow audio only from a gesture; the seat itself follows
    /// as [`OnlineCall::Watch`]).
    WatchPressed,
    /// Back.
    Leave,
}

pub type OnlineShell = Rc<dyn Fn(OnlineCall, &mut Cx)>;

pub use super::online_home::PRACTICE;

/// What the page keeps beside the online state: the invite field's text
/// and whether what was opened from it was no invite; what became of the
/// sign-in code's copy, and how often what the page shows changed of its
/// own (the model's version moves with it).
#[derive(Default)]
struct Draft {
    invite: String,
    not_one: bool,
    copied: Copied,
    changed: u64,
}

/// An invite page's sign-in code's plate ([`Block::Code`], round DC):
/// pressed, the code is copied.
pub const CODE: &str = "code";

/// The page for `which` as `online` stands.
fn doc(which: &OnlinePage, online: &Online, draft: &Draft) -> PageDoc {
    match which {
        OnlinePage::Home | OnlinePage::JoinLink => join_doc(draft),
        OnlinePage::Invite(_) => invite_doc(online, &draft.copied),
    }
}

fn account_block(online: &Online) -> Block {
    Block::Muted(
        match online.account() {
            Account::SignedIn(me) => m::account_signed_in(UiText::data(&me.display_name)),
            Account::SignedOut => m::account_signed_out(),
            Account::Unknown | Account::Checking => m::account_checking(),
            Account::Unreachable => m::account_unreachable(),
        }
        .into(),
    )
}

/// Desktop's attempt's code while the browser's page waits for it,
/// grouped as it is typed there (the server's confirmation page: nothing
/// goes to Twitch without it).
fn waiting_code(online: &Online) -> Option<String> {
    match online.sign_in_state() {
        SignIn::Waiting { code: Some(c), .. } => Some(api::grouped_code(c)),
        _ => None,
    }
}

/// A failed sign-in, worded: wrong codes typed in the browser's page
/// said as such, any other reason by its code.
pub fn sign_in_failed(code: &str) -> UiText {
    match code {
        api::TOO_MANY_CODES => m::sign_in_too_many_codes(),
        code => m::sign_in_failed(UiText::data(code)),
    }
}

/// Signing in, where it stands (nothing when idle); `retry` offers Try
/// again after a cancel or a failure (an invite's page has its own Join);
/// desktop's code on its plate (round DC: as the sign-in dialog has it),
/// `copied` what became of its copy: Copied on the plate, or the
/// clipboard's refusal under it.
fn sign_in_blocks(online: &Online, blocks: &mut Vec<Block>, retry: bool, copied: &Copied) {
    match online.sign_in_state() {
        SignIn::Idle => {}
        SignIn::Starting { .. } | SignIn::Completing { .. } => {
            blocks.push(Block::Note(m::sign_in_completing().into()));
        }
        SignIn::Waiting { .. } => {
            if let Some(code) = waiting_code(online) {
                blocks.push(Block::Note(m::sign_in_code_type().into()));
                blocks.push(Block::Code {
                    id: CODE.into(),
                    code,
                    copied: copied.shown(),
                });
                if copied.refused() {
                    blocks.push(Block::Note(super::code_plate::refusal().into()));
                }
            }
            blocks.push(Block::Note(m::sign_in_waiting().into()));
            blocks.push(Block::Actions(vec![
                Action::new("browser", m::sign_in_again_browser()),
                Action::new("cancel", m::sign_in_cancel()),
            ]));
        }
        SignIn::Canceled { .. } => {
            blocks.push(Block::Note(m::sign_in_canceled().into()));
            if retry {
                blocks.push(Block::Actions(vec![Action::new(
                    "retry",
                    m::sign_in_retry(),
                )]));
            }
        }
        SignIn::Failed { code, .. } => {
            blocks.push(Block::Note(sign_in_failed(code).into()));
            if retry {
                blocks.push(Block::Actions(vec![Action::new(
                    "retry",
                    m::sign_in_retry(),
                )]));
            }
        }
    }
}

/// Join room: the field, Open invite, and what was pasted when it was
/// no invite.
fn join_doc(draft: &Draft) -> PageDoc {
    let mut blocks = vec![
        Block::Field {
            id: "invite".into(),
            label: m::invite_field().into(),
            value: draft.invite.clone(),
            hint: m::invite_field_hint().into(),
        },
        Block::Actions(vec![Action::new("invite-open", m::invite_go()).primary()]),
    ];
    if draft.not_one {
        // A room's page address (feedback round AA): it lets nobody in,
        // and the person is told whose link they need.
        let text = if api::room_address(&draft.invite) {
            m::invite_room_address()
        } else {
            m::invite_not_one()
        };
        blocks.push(Block::Note(text.into()));
    }
    PageDoc {
        title: PageTitle::new(m::join_title(), m::join_heading()),
        blocks,
    }
}

/// Why an invite does not admit, or a join was refused, worded.
pub fn invite_problem(p: &Problem) -> UiText {
    match p.code.as_str() {
        "invite_expired" => m::invite_expired(),
        "invite_rotated" => m::invite_rotated(),
        "invite_unknown" | "invite_room" | "invite_missing" => m::invite_unknown(),
        "room_closed" | "room_unknown" => m::invite_room_closed(),
        "admission_closed" => m::invite_closed(),
        "room_full" => m::invite_full(),
        // Revision 18: the host's Twitch lists keep them out; one neutral
        // line for a ban, a timeout and a block.
        "not_admitted" => m::link_not_admitted(),
        "unreachable" => m::invite_unreachable(),
        // A relay that could not reach the room in time: try again
        // shortly (the server's `503 relay_unready`).
        "relay_unready" => m::invite_unreachable(),
        // The audience join's (`ddi_room::audience::AudienceRefusal`).
        "audience_full" => m::audience_full(),
        "audience_closed" => m::audience_closed(),
        "too_many_seats" => m::audience_too_many_seats(),
        // Its words for someone watching without signing in
        // (`api::worded_for`): seats are counted by network.
        api::TOO_MANY_ON_NETWORK => m::audience_too_many_network(),
        "audience_busy" => m::audience_busy(),
        // The same for someone signed in (`api::worded_for`): an
        // account's joins are counted, not a network's.
        api::BUSY_ACCOUNT => m::audience_busy_account(),
        "audience_link_unknown" => m::audience_link_unknown(),
        "no_audience" => m::audience_none(),
        // The room's authority is newer than this game (round B1).
        ddi_room::UPDATE_REQUIRED => m::update_required(),
        // The room's authority is older than this game, or says no
        // revision (round R2): the server is being updated.
        ddi_room::SERVER_BEHIND => m::server_updating(),
        code => m::invite_refused(UiText::data(code)),
    }
}

/// What joining now means, from the preview's admission.
pub fn admission_text(a: Admission) -> UiText {
    match a {
        Admission::Open => m::invite_open(),
        Admission::NextMatch => m::invite_next_match(),
        Admission::NextStage => m::invite_next_song(),
        Admission::Closed => m::invite_closed(),
        Admission::Full => m::invite_full(),
    }
}

/// What joining now means, from the preview: the room full of players
/// (`Preview::players_full`) joined to watch.
pub fn preview_text(p: &Preview) -> UiText {
    if p.kind == api::InviteKind::Audience {
        return m::invite_audience();
    }
    match p.admission {
        Admission::Full if p.audience => m::invite_full_audience(),
        Admission::Open | Admission::NextMatch | Admission::NextStage
            if p.kind == api::InviteKind::Watch =>
        {
            m::invite_watch()
        }
        Admission::Open | Admission::NextMatch | Admission::NextStage if p.players_full => {
            m::invite_full_watch()
        }
        a => admission_text(a),
    }
}

/// An invite page's button that watches with the room's audience.
pub const AUDIENCE: &str = "audience";

/// An invite page's Reload, where the room's authority is newer than the
/// page (the web).
pub const RELOAD: &str = "reload";

/// An invite's page as its notes' text and its actions' ids (tests).
#[cfg(test)]
pub(crate) fn invite_page(online: &Online) -> (Vec<String>, Vec<String>) {
    let mut notes = Vec::new();
    let mut actions = Vec::new();
    for b in invite_doc(online, &Copied::default()).blocks {
        match b {
            Block::Note(t) => notes.push(t),
            Block::Code { code, .. } => notes.push(code),
            Block::Actions(a) => actions.extend(a.into_iter().map(|a| a.id)),
            _ => {}
        }
    }
    (notes, actions)
}

/// An invite's page's plain lines (tests).
#[cfg(test)]
pub(crate) fn invite_texts(online: &Online) -> Vec<String> {
    invite_doc(online, &Copied::default())
        .blocks
        .into_iter()
        .filter_map(|b| match b {
            Block::Text(t) => Some(t),
            _ => None,
        })
        .collect()
}

/// An invite's page; `copied`, what became of its sign-in code's copy.
fn invite_doc(online: &Online, copied: &Copied) -> PageDoc {
    let mut blocks = Vec::new();
    let view = online.invite();
    let mut joinable = false;
    let mut watch = false;
    // The room's audience offered: its own link, or the member bound
    // reached (plan `multiplayer-audience`).
    let audience = view.is_some_and(|v| v.audience());
    let audience_link = view.is_some_and(|v| v.audience_link());
    // Refused by the host's Twitch lists (revision 18, B6): the neutral
    // line alone, never "You can join now" above it (Join stays: a
    // timeout ends).
    let not_admitted = view
        .and_then(|v| v.refused.as_ref())
        .is_some_and(|p| p.code == "not_admitted");
    match view.and_then(|v| v.preview.as_ref()) {
        None => blocks.push(Block::Text(m::invite_reading().into())),
        Some(Ok(p)) => {
            blocks.push(Block::Subheading(UiText::data(&p.room_name).into()));
            blocks.push(Block::Text(
                m::invite_host(super::room::shown_name(&p.host_display_name, p.host_bot)).into(),
            ));
            if !audience_link {
                blocks.push(Block::Muted(m::invite_members(p.members).into()));
            }
            if let Some(n) = p.audience_count.filter(|n| *n > 0) {
                blocks.push(Block::Muted(m::audience_watching(n).into()));
            }
            if !not_admitted {
                blocks.push(Block::Text(preview_text(p).into()));
            }
            joinable = matches!(
                p.admission,
                Admission::Open | Admission::NextMatch | Admission::NextStage
            )
                && !audience_link;
            watch = p.kind == api::InviteKind::Watch;
        }
        Some(Err(p)) => blocks.push(Block::Note(invite_problem(p).into())),
    }
    let offered_now = view.is_some_and(|v| v.offered);
    let mut update = false;
    if let Some(p) = view.and_then(|v| v.refused.as_ref()) {
        // A join refused at the member bound with the audience offered:
        // said as the offer.
        if offered_now && p.code == "room_full" {
            blocks.push(Block::Note(m::invite_full_audience().into()));
            joinable = false;
        } else if p.code == ddi_room::UPDATE_REQUIRED {
            // A plain page: said, with a real reload of the page on the
            // web; desktop needs a newer build (Back alone).
            let web = online.config.platform == crate::state::online::Platform::Web;
            blocks.push(Block::Note(
                if web {
                    m::update_reload()
                } else {
                    m::update_required()
                }
                .into(),
            ));
            update = web;
            joinable = false;
        } else {
            blocks.push(Block::Note(invite_problem(p).into()));
        }
    }
    blocks.push(Block::Gap);
    // An audience link's page says nothing of an account unless one is
    // signed in: watching asks for none.
    if !audience_link || online.me().is_some() {
        blocks.push(account_block(online));
    }
    sign_in_blocks(online, &mut blocks, !joinable && !audience, copied);
    let mut actions = Vec::new();
    if update {
        actions.push(Action::new(RELOAD, m::update_reload_button()).primary());
    } else if view.is_some_and(|v| v.joining) {
        blocks.push(Block::Note(if audience {
            m::audience_joining().into()
        } else {
            m::invite_joining().into()
        }));
    } else if audience && !joinable && !online.sign_in_state().busy() {
        // Signed in or not: the audience asks for no sign-in.
        actions.push(
            Action::new(
                AUDIENCE,
                if audience_link {
                    m::invite_watch_join()
                } else {
                    m::invite_audience_join()
                },
            )
            .primary(),
        );
    } else if joinable && !online.sign_in_state().busy() {
        actions.push(if online.me().is_some() {
            Action::new(
                "join",
                if watch {
                    m::invite_watch_join()
                } else {
                    m::invite_join()
                },
            )
            .primary()
        } else {
            Action::new("join", m::invite_sign_in()).primary()
        });
    }
    actions.push(Action::new("back", ddi_l10n::msg::common::back()));
    blocks.push(Block::Actions(actions));
    // Round TU2: where this page signs a person in (its Sign in with
    // Twitch to join, desktop's code, a Join after a cancel or a
    // failure), the sign-in dialog's quiet line and its two links.
    let signing_in = matches!(
        online.sign_in_state(),
        SignIn::Idle | SignIn::Waiting { .. } | SignIn::Canceled { .. } | SignIn::Failed { .. }
    );
    let waiting = matches!(online.sign_in_state(), SignIn::Waiting { .. });
    if online.me().is_none() && signing_in && (joinable || waiting) && !update {
        blocks.push(Block::Muted(super::online_home::sign_in_agreement().into()));
        blocks.push(Block::Link {
            label: ddi_l10n::msg::pages::terms().into(),
            url: super::credits::terms_url(),
        });
        blocks.push(Block::Link {
            label: ddi_l10n::msg::pages::privacy().into(),
            url: super::credits::privacy_url(),
        });
    }
    PageDoc {
        title: PageTitle::new(m::invite_title(), m::invite_heading()),
        blocks,
    }
}

/// Join room or an invite's page, over the online state: what the page
/// follows and hands on to the shell.
pub struct OnlinePageModel {
    online: SharedOnline,
    which: OnlinePage,
    draft: Rc<RefCell<Draft>>,
    shell: OnlineShell,
}

impl OnlinePageModel {
    /// Its page ([`FedPage`]).
    fn page(
        env: Env,
        online: SharedOnline,
        which: OnlinePage,
        shell: OnlineShell,
    ) -> FedPage<OnlinePageModel> {
        {
            let mut o = online.borrow_mut();
            match &which {
                OnlinePage::Home | OnlinePage::JoinLink => {}
                OnlinePage::Invite(invite) => {
                    if o.invite().is_none_or(|v| &v.invite != invite) {
                        o.open_invite(invite);
                    }
                }
            }
        }
        let draft = Rc::new(RefCell::new(Draft::default()));
        let feed: PageFeed = Rc::new(RefCell::new(None));
        let first = doc(&which, &online.borrow(), &draft.borrow());
        let name = match which {
            OnlinePage::Home | OnlinePage::JoinLink => "join-link",
            OnlinePage::Invite(_) => "invite",
        };
        let page_shell: super::page::PageShell = {
            let online = online.clone();
            let shell = shell.clone();
            let draft = draft.clone();
            let which = which.clone();
            Rc::new(move |call, cx| {
                let mut o = online.borrow_mut();
                match call {
                    // Join room is over the home: back to it.
                    PageCall::Leave if !matches!(which, OnlinePage::Invite(_)) => {
                        cx.close(true);
                        return None;
                    }
                    PageCall::Leave => {
                        drop(o);
                        shell(OnlineCall::Leave, cx);
                        return None;
                    }
                    PageCall::Field { id, text } if id == "invite" => {
                        let mut d = draft.borrow_mut();
                        d.invite = text;
                        d.not_one = false;
                        return None;
                    }
                    PageCall::Field { .. } => return None,
                    PageCall::Button(id) => match id.as_str() {
                        PRACTICE => {
                            drop(o);
                            shell(OnlineCall::Practice, cx);
                            return None;
                        }
                        "private" => o.private_room(),
                        "signin" => o.sign_in(match &which {
                            OnlinePage::Home | OnlinePage::JoinLink => Dest::Home,
                            OnlinePage::Invite(i) => Dest::Join(i.clone()),
                        }),
                        "signout" => o.sign_out(),
                        "browser" => o.open_browser_again(),
                        // The code to the clipboard, as shown; what became
                        // of it said once the shell answers (`Copied`).
                        CODE => {
                            let code = waiting_code(&o)?;
                            cx.request(draft.borrow_mut().copied.press(code));
                        }
                        "cancel" => o.cancel_sign_in(),
                        "retry" => {
                            let dest = match o.sign_in_state() {
                                SignIn::Canceled { dest } | SignIn::Failed { dest, .. } => {
                                    dest.clone()
                                }
                                _ => Dest::Home,
                            };
                            o.sign_in(dest);
                        }
                        "join" => o.join_invite(),
                        RELOAD => {
                            drop(o);
                            cx.request(crate::UiRequest::Reload);
                            return None;
                        }
                        AUDIENCE => {
                            o.watch_audience();
                            drop(o);
                            shell(OnlineCall::WatchPressed, cx);
                            return Some(doc(&which, &online.borrow(), &draft.borrow()));
                        }
                        "invite-open" => {
                            let found = api::invite_in(&draft.borrow().invite);
                            match found {
                                Some(invite) => {
                                    drop(o);
                                    shell(OnlineCall::OpenInvite(invite), cx);
                                    return None;
                                }
                                None => draft.borrow_mut().not_one = true,
                            }
                        }
                        "back" => {
                            drop(o);
                            shell(OnlineCall::Leave, cx);
                            return None;
                        }
                        _ => return None,
                    },
                }
                // What the press did, said at once (redirects and rooms
                // are handed on in the next update).
                Some(doc(&which, &o, &draft.borrow()))
            })
        };
        let page = PageScreen::new(env, name, first).with_shell(page_shell, feed.clone());
        let model = OnlinePageModel {
            online,
            which,
            draft,
            shell,
        };
        FedPage::fed(page, feed, model)
    }
}

impl PageModel for OnlinePageModel {
    fn version(&self) -> u64 {
        // What the page shows of its own (its code's Copied over) moves it
        // too.
        self.online
            .borrow()
            .version()
            .wrapping_add(self.draft.borrow().changed << 40)
    }

    fn doc(&self) -> PageDoc {
        doc(&self.which, &self.online.borrow(), &self.draft.borrow())
    }

    fn message(&mut self, message: &crate::Message, cx: &mut Cx) {
        let mut d = self.draft.borrow_mut();
        if d.copied.heard(message, cx.time()) {
            d.changed += 1;
        }
    }

    fn never_sent(&mut self, request: &crate::UiRequest) {
        let mut d = self.draft.borrow_mut();
        if d.copied.never_sent(request) {
            d.changed += 1;
        }
    }

    fn tick(&mut self, cx: &mut Cx) {
        {
            let mut d = self.draft.borrow_mut();
            if d.copied.expire(cx.time()) {
                d.changed += 1;
            }
            // The code gone (signed in, canceled, failed): another
            // attempt's says nothing of this one's copy.
            if waiting_code(&self.online.borrow()).is_none() {
                d.copied = Copied::default();
            }
        }
        let now = cx.wall_ms();
        let (redirect, entered, seated) = {
            let mut o = self.online.borrow_mut();
            o.poll(now);
            (o.take_redirect(), o.take_entered(), o.take_seated())
        };
        if let Some(r) = redirect {
            (self.shell)(OnlineCall::Redirect(r), cx);
        }
        if let Some(s) = seated {
            (self.shell)(
                OnlineCall::Watch {
                    link: s.link,
                    ticket: s.ticket,
                },
                cx,
            );
        }
        if let Some(room) = entered {
            (self.shell)(OnlineCall::EnterRoom(room), cx);
        }
    }
}

/// Join room or an invite's page, over the online state: a page fed
/// by it ([`FedPage`]). The multiplayer home is a screen of its own
/// ([`super::online_home::Home`]).
pub type OnlineScreen = FedPage<OnlinePageModel>;

impl OnlineScreen {
    /// The page `which` (Join room or an invite's; the home's own
    /// screen is [`super::online_home::Home`]) as `online` stands.
    pub fn new(env: Env, online: SharedOnline, which: OnlinePage, shell: OnlineShell) -> Self {
        OnlinePageModel::page(env, online, which, shell)
    }
}
