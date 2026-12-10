//! The multiplayer prototype on desktop
//! (`docs/plans/multiplayer-prototype-progress.md`, M2; behind no switch
//! since 2026-11-14): the multiplayer home, the practice room over it and song select choosing a stage's
//! song over the room, all on the UI's stack. The room lives here for the
//! run, so leaving it and coming back finds it as it was; Leave room
//! forgets it. The screens are the UI core's (`ddi_ui::screens::room`),
//! bound to the shared practice state; nothing of the room is kept here.
//!
//! An online room's (M5d) stage songs: the host's pick uploaded as the
//! room's share under its grant ([`upload`], on a thread), each member's
//! preparation from the library or from the room's share (read into the
//! cache on a thread, `crate::share::load`), both reporting through the
//! room client's inbox ([`inbox`]); its stages played over the room as
//! practice's are, the player's own run reported to the room ([`report`]).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};

use ddi_ui::Cx;
use ddi_ui::screens::Env;
use ddi_ui::screens::online::{OnlineCall, OnlinePage, OnlineScreen, OnlineShell};
use ddi_ui::screens::online_home::Home;
use ddi_ui::screens::room::{RoomCall, RoomShell};
use ddi_ui::screens::select::{SelectCall, SelectScreen};
use ddi_ui::state::online::Redirect;
use ddi_ui::state::place::MenuPlace;
use ddi_ui::state::settings::Settings;
use ddi_ui::state::room::{
    Inbox, LoadJob, LoadProblem, PreloadJob, PreloadProblem, SharedFound, SharedRoom, ShellNews,
    UploadJob, prepare_stage,
};

use crate::preview::SharedPlayer;
use crate::songs::Songs;

thread_local! {
    static ROOM: RefCell<Option<SharedRoom>> = const { RefCell::new(None) };
    /// Where the online room's threads send their news ([`inbox`]).
    static NEWS: RefCell<Option<Sender<ShellNews>>> = const { RefCell::new(None) };
    /// Where the audience's threads send theirs ([`audience_inbox`]).
    static AUDIENCE_NEWS: RefCell<Option<NewsTx>> = const { RefCell::new(None) };
    /// The songs' checks' thread ([`Checker`]), made with the first.
    static CHECKER: RefCell<Option<Checker>> = const { RefCell::new(None) };
    /// TESTING ONLY: the seed the next practice room's CPUs are drawn
    /// from in place of the time it is made ([`seed_for_tests`]).
    static TEST_SEED: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
    /// TESTS AND TOOLS ONLY: the wall clock (ms since the epoch) the next
    /// practice room is made on, in place of the system's
    /// ([`clock_for_tests`]).
    static TEST_CLOCK: RefCell<Option<Rc<dyn Fn() -> u64>>> = const { RefCell::new(None) };
}

/// The room a stage handed to the play host is of (`crate::play::Request`
/// carries it): a member's client, or a seat's in the room's audience, and
/// the wall clock (ms since the epoch) a live stage's play reads the
/// room's clock through (the system's; a test's fake one).
#[derive(Clone)]
pub struct StageRoom {
    pub client: StageClient,
    pub wall_ms: Rc<dyn Fn() -> u64>,
}

/// Whose client a stage's room is.
#[derive(Clone)]
pub enum StageClient {
    /// A member's (practice's or an online room's): the stage is theirs to
    /// play, report or leave.
    Member(SharedRoom),
    /// A seat's in the room's audience: its play is fed by it and reports
    /// nothing.
    Audience(ddi_ui::state::audience::SharedAudience),
}

impl StageRoom {
    /// Member `room`'s, on the system's wall clock.
    pub fn member(room: SharedRoom) -> StageRoom {
        StageRoom {
            client: StageClient::Member(room),
            wall_ms: Rc::new(crate::clock::now_ms),
        }
    }

    /// Watched with the room's audience through `seat`, on the system's
    /// wall clock.
    pub fn audience(seat: ddi_ui::state::audience::SharedAudience) -> StageRoom {
        StageRoom {
            client: StageClient::Audience(seat),
            wall_ms: Rc::new(crate::clock::now_ms),
        }
    }

    /// The audience's seat, where the stage is watched with it.
    pub fn seat(&self) -> Option<&ddi_ui::state::audience::SharedAudience> {
        match &self.client {
            StageClient::Audience(a) => Some(a),
            StageClient::Member(_) => None,
        }
    }

    /// The member's room, where the stage is theirs.
    pub fn room(&self) -> Option<&SharedRoom> {
        match &self.client {
            StageClient::Member(r) => Some(r),
            StageClient::Audience(_) => None,
        }
    }

    /// Watched with the room's audience.
    pub fn is_audience(&self) -> bool {
        matches!(self.client, StageClient::Audience(_))
    }

    /// The local player's attack policy as stage `order`'s play starts: the
    /// one they have in its room now where it is the room's stage (it may
    /// have changed on the stage's prompt), else the order's own.
    pub fn targeting(
        &self,
        order: &ddi_ui::state::room::StageOrder,
    ) -> ddi_room::attacks::Targeting {
        let Some(room) = self.room() else {
            return order.targeting;
        };
        let r = room.borrow();
        if r.me() == order.me && r.stage_started(order.stage) {
            r.my_targeting()
        } else {
            order.targeting
        }
    }

    /// Stage `order`'s `of` as its play starts (round AC): the room's,
    /// where the Ready card may have made it the match's last song since
    /// the order was made.
    pub fn stage_of(&self, order: &ddi_ui::state::room::StageOrder) -> u16 {
        let Some(room) = self.room() else {
            return order.of;
        };
        let r = room.borrow();
        if r.me() == order.me && r.stage_started(order.stage) {
            r.stage_of(order.stage)
        } else {
            order.of
        }
    }

    /// Stage `order`'s own starting chart as its play starts (room model
    /// revision 23): the room's, where it is the room's stage (it may have
    /// been told or chosen on the stage's Ready card since the order was
    /// made), else the order's own.
    pub fn start(&self, order: &ddi_ui::state::room::StageOrder) -> Option<ddi_room::ChartKey> {
        match self.room() {
            Some(room) => room.borrow().start_for(order),
            None => order.start.clone(),
        }
    }

    /// Stage `order`'s room client for its play, where the room plays it
    /// live (`ddi_session::battle::live`): the play starts at the room's
    /// instant and streams through it (watched with the room's audience,
    /// its seat's client feeds it).
    pub fn live_handle(
        &self,
        order: &ddi_ui::state::room::StageOrder,
    ) -> Option<ddi_session::battle::live::LiveHandle> {
        order.live.as_ref()?;
        let room: Rc<RefCell<dyn ddi_ui::state::room::LiveRoom>> = match &self.client {
            StageClient::Member(r) => r.clone(),
            StageClient::Audience(a) => a.clone(),
        };
        Some(ddi_session::battle::live::LiveHandle {
            room,
            wall_ms: self.wall_ms.clone(),
            // The clock a play's frames are timed on.
            host_s: Rc::new(|| crate::clock::now().0),
        })
    }

    /// A stage's outcome (`ddi_session::battle`), reported to the room that
    /// handed it over (`ddi_session::battle::report_outcome`: the policy the
    /// play left the player with kept for the next stage wherever the stage
    /// had attacks, online too). How the match ended for the player, where
    /// that was its last stage (an online room's is not known yet: `None`).
    /// Watched with the audience: nothing is reported (it is no member).
    pub fn report(
        &self,
        outcome: ddi_session::battle::StageOutcome,
    ) -> Option<ddi_ui::state::room::MatchEnd> {
        let room = self.room()?;
        let reported = ddi_session::battle::report_outcome(&mut room.borrow_mut(), outcome);
        if let Err(why) = reported.taken {
            let (refusal, why) = ddi_ui::state::room::records::refusal_words(&why);
            ddi_log::warn!(target: "ddi::room", refusal, why, "the stage's outcome was refused");
        }
        reported.ending
    }

    /// A stage's prompt left (its Back, M7b;
    /// `ddi_session::battle::leave_prompt`): before the room started it,
    /// the player withdraws; once on, a forfeit, an online room's as the
    /// player's own report, a practice's CPUs played to their end on
    /// `song` (as read) and the stage reported; without a song to play
    /// them on, the match stops. Watched with the room's audience: nothing
    /// to leave (it is no member).
    pub fn leave_prompt(
        &self,
        order: &ddi_ui::state::room::StageOrder,
        song: Option<&ddi_chart::Song>,
    ) {
        use ddi_session::battle::LeftPrompt;
        let Some(room) = self.room() else {
            return;
        };
        match ddi_session::battle::leave_prompt(&mut room.borrow_mut(), order, song) {
            LeftPrompt::Forfeited(Err(why)) => {
                let (refusal, why) = ddi_ui::state::room::records::refusal_words(&why);
                ddi_log::warn!(target: "ddi::room", refusal, why, "the forfeit was refused")
            }
            LeftPrompt::Lost(Some(e)) => ddi_log::warn!(
                target: "ddi::room",
                stage = order.number,
                error = %e,
                "the stage's prompt was left"
            ),
            _ => {}
        }
    }
}

impl std::fmt::Debug for StageRoom {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.is_audience() {
            "StageRoom(audience)"
        } else {
            "StageRoom(member)"
        })
    }
}

impl PartialEq for StageRoom {
    fn eq(&self, other: &StageRoom) -> bool {
        match (&self.client, &other.client) {
            (StageClient::Member(a), StageClient::Member(b)) => Rc::ptr_eq(a, b),
            (StageClient::Audience(a), StageClient::Audience(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }
}

/// Where an online room's threads send their news: one room client's
/// [`Inbox`] (the run's room's, [`inbox`], or a bot's, `crate::bots`).
#[derive(Clone)]
pub struct NewsTx(Sender<ShellNews>);

/// The online room client's inbox: what this module's threads report.
pub fn inbox() -> Inbox {
    let (tx, inbox) = news_inbox();
    NEWS.with_borrow_mut(|n| *n = Some(tx.0));
    inbox
}

/// A room client's inbox of its own, and where its threads' news goes
/// ([`upload_with`], [`prepare_online_with`]).
pub fn news_inbox() -> (NewsTx, Inbox) {
    let (tx, rx) = channel::<ShellNews>();
    let inbox: Inbox = Box::new(move || rx.try_iter().collect());
    (NewsTx(tx), inbox)
}

fn news() -> Option<NewsTx> {
    NEWS.with_borrow(|n| n.clone().map(NewsTx))
}

/// An online room's stage song uploaded as the room's share under its
/// grant, on a thread (`crate::share::upload_room`), its news to the
/// online room's [`inbox`].
pub fn upload(job: UploadJob) {
    if let Some(tx) = news() {
        upload_with(&tx, job);
    }
}

/// [`upload`], its news to `tx`.
pub fn upload_with(tx: &NewsTx, job: UploadJob) {
    let tx = tx.0.clone();
    let song = job.song.id.clone();
    let stage = job.stage;
    let entry = job.entry;
    let grant = job.grant;
    let spawned = std::thread::Builder::new()
        .name("ddi-room-upload".into())
        .spawn(move || {
            let progress_tx = tx.clone();
            let mut progress = move |done: f64, total: f64| {
                let news = match entry {
                    // A song added to the room's list (revision 17).
                    Some(song) => ShellNews::SongProgress { song, done, total },
                    None => ShellNews::Progress { stage, done, total },
                };
                let _ = progress_tx.send(news);
            };
            let result = crate::share::upload_room(&song, &grant, &mut progress);
            if let Err(e) = &result {
                match entry {
                    Some(song) => ddi_log::warn!(
                        target: "ddi::room",
                        song = %song,
                        error = %crate::logging::share_said(e),
                        "the room's song was not shared"
                    ),
                    None => ddi_log::warn!(
                        target: "ddi::room",
                        stage = %stage,
                        error = %crate::logging::share_said(e),
                        "the stage's song was not shared"
                    ),
                }
            }
            let _ = tx.send(match entry {
                Some(song) => ShellNews::SongUploaded { song, result },
                None => ShellNews::Uploaded { stage, result },
            });
        });
    if let Err(e) = spawned {
        ddi_log::warn!(
            target: "ddi::room",
            stage = %stage,
            error = %e,
            "no thread to share the stage's song"
        );
    }
}

/// A check of a stage's song as its preparation read it (a bot's: its
/// CPU plans the chart), on the thread that read it: the job, the song
/// and its chart's index. Refused, the stage fails to load.
pub type SongCheck =
    Arc<dyn Fn(&LoadJob, ddi_chart::Song, usize) -> Result<(), LoadProblem> + Send + Sync>;

/// An online room's stage song prepared on this device: the host's from
/// the library at once; a member's from the room's share, read into the
/// cache on a thread and found by the digest chosen (its news to the
/// online room's [`inbox`]).
pub fn prepare_online(room: &SharedRoom, job: LoadJob) {
    prepare_online_with(news().as_ref(), room, job, None);
}

/// [`prepare_online`], a share's news to `tx`, the song as read checked
/// by `check` where there is one.
pub fn prepare_online_with(
    tx: Option<&NewsTx>,
    room: &SharedRoom,
    job: LoadJob,
    check: Option<SongCheck>,
) {
    let Some(share) = job.share.clone() else {
        prepare_library(room, &job, true, check.as_ref());
        return;
    };
    let Some(tx) = tx.map(|t| t.0.clone()) else {
        return;
    };
    let spawned = std::thread::Builder::new()
        .name("ddi-room-share".into())
        .spawn(move || {
            let result = (|| {
                let loaded = crate::share::load_in(job.store.as_deref(), &share, &|| {}).map_err(|e| {
                    ddi_log::warn!(
                        target: "ddi::room",
                        error = %crate::logging::share_said(&e),
                        "the room's share was not read"
                    );
                    LoadProblem::Download
                })?;
                crate::library::register_room_songs(&loaded.songs);
                let song = crate::play::load::read_chart(&job.song).map_err(|e| {
                    ddi_log::warn!(
                        target: "ddi::room",
                        song = %ddi_ui::said::song(&job.song),
                        error = %ddi_session::said::load_failure(&e),
                        "the stage's song is unreadable"
                    );
                    ddi_ui::state::room::limits::load_problem_of(&e)
                })?;
                let prepared = prepare_stage(&job, &song, &mut |e| {
                    ddi_log::warn!(
                        target: "ddi::room",
                        song = %ddi_ui::said::song(&job.song),
                        error = %e,
                        "the stage's song was not prepared"
                    )
                })?;
                if let Some(check) = &check {
                    check(&job, song, prepared.index)?;
                }
                let first = loaded.songs.first().ok_or(LoadProblem::Download)?;
                Ok(Box::new(SharedFound {
                    entry: first.entry.clone(),
                    index: prepared.index,
                    pack: first.pack.clone(),
                    banner: first.entry.banner.as_deref().map(|b| first.source(b)),
                    background: first.entry.background.as_deref().map(|b| first.source(b)),
                    live: prepared.live,
                }))
            })();
            let _ = tx.send(ShellNews::PreparedShared {
                job: Box::new(job),
                result,
            });
        });
    if let Err(e) = spawned {
        ddi_log::warn!(target: "ddi::room", error = %e, "no thread to prepare the stage's song");
    }
}

/// Stage 2 of the room's song list: a listed song downloaded ahead into
/// the room's store on a thread (its listing and banner, or its chart,
/// music and pictures, never a movie), or deleted from it; its news to the
/// online room's [`inbox`].
pub fn preload(job: PreloadJob) {
    if let Some(tx) = news() {
        preload_with(&tx, job);
    }
}

/// [`preload`], its news to `tx`.
pub fn preload_with(tx: &NewsTx, job: PreloadJob) {
    let tx = tx.0.clone();
    let spawned = std::thread::Builder::new()
        .name("ddi-room-ahead".into())
        .spawn(move || match job {
            PreloadJob::Listing { song, share, store } => {
                let result = crate::share::listing_in(&store, &share).map_err(|e| {
                    ddi_log::warn!(
                        target: "ddi::room",
                        song = %song,
                        error = %crate::logging::share_said(&e),
                        "the room's song's listing was not read"
                    );
                    PreloadProblem::Download
                });
                let _ = tx.send(ShellNews::Listed {
                    song,
                    result: result.map(Box::new),
                });
            }
            PreloadJob::Song {
                song,
                share,
                store,
                stop,
            } => {
                let progress_tx = tx.clone();
                let said = std::cell::Cell::new(0u64);
                let bytes = |done: u64, total: u64| {
                    // A few times a megabyte at most.
                    if done == total || done >= said.get() + 256 * 1024 {
                        said.set(done);
                        let _ = progress_tx.send(ShellNews::AheadProgress {
                            song,
                            done: done as f64,
                            total: total as f64,
                        });
                    }
                };
                let result =
                    crate::share::load_with(Some(&store), &share, &|| {}, &bytes, &|| stop.stopped());
                let result = match result {
                    // Stopped as it ended (the room left: its store goes):
                    // nothing of it added to the library.
                    _ if stop.stopped() => Err(PreloadProblem::Stopped),
                    Ok(loaded) => {
                        crate::library::register_room_songs(&loaded.songs);
                        Ok(())
                    }
                    Err(e) => {
                        ddi_log::warn!(
                            target: "ddi::room",
                            song = %song,
                            error = %crate::logging::share_said(&e),
                            "the room's song was not downloaded"
                        );
                        Err(PreloadProblem::Download)
                    }
                };
                let _ = tx.send(ShellNews::Ahead { song, result });
            }
            PreloadJob::Forget { share, store } => crate::share::forget_in(&store, &share),
        });
    if let Err(e) = spawned {
        ddi_log::warn!(target: "ddi::room", error = %e, "no thread to download the room's song");
    }
}

/// The room watched with its audience's inbox: its stages' songs read
/// from the room's share on threads ([`prepare_audience`]).
pub fn audience_inbox() -> ddi_ui::state::audience::AudienceInbox {
    let (tx, inbox) = news_inbox();
    AUDIENCE_NEWS.with_borrow_mut(|n| *n = Some(tx));
    inbox
}

/// A stage's song of the room watched with its audience, read from the
/// room's share on a thread (as a member's, [`prepare_online_with`]).
pub fn prepare_audience(job: LoadJob) {
    if job.share.is_none() {
        return;
    }
    let tx = AUDIENCE_NEWS.with_borrow(Clone::clone);
    // A share's preparation never touches the room it is given.
    prepare_online_with(tx.as_ref(), &current(), job, None);
}

/// Whether the run's room has a stage due for the player (round PL:
/// nothing is drawn ahead meanwhile); none made for the asking.
pub fn stage_due() -> bool {
    ROOM.with_borrow(|r| {
        r.as_ref()
            .is_some_and(|room| room.try_borrow().is_ok_and(|c| c.stage_due().is_some()))
    })
}

/// The run's practice room, made at first.
pub fn current() -> SharedRoom {
    let room = ROOM.with(|r| {
        r.borrow_mut()
            .get_or_insert_with(|| {
                let now = TEST_CLOCK
                    .with_borrow(|c| c.as_ref().map(|c| c()))
                    .unwrap_or_else(crate::clock::now_ms);
                use ddi_ui::state::room::{RoomClient, development, practice_room};
                match (TEST_SEED.get(), development().cpus) {
                    (None, _) => practice_room(now),
                    (Some(seed), 0) => RoomClient::shared(now, seed),
                    (Some(seed), cpus) => {
                        Rc::new(RefCell::new(RoomClient::development(now, seed, cpus)))
                    }
                }
            })
            .clone()
    });
    // The player's own row: their signed-in name where they are (not
    // while the room is borrowed: the next hand-over sets it).
    if let Ok(mut r) = room.try_borrow_mut() {
        r.set_own_name(crate::online::signed_in_name());
    }
    room
}

/// DEVELOPMENT ONLY: practice against `cpus` CPUs, beyond the cap, from
/// the next practice room on (the one there is left): for trying the
/// miniature fields with far more opponents. Never from a menu.
pub fn develop(cpus: u16) {
    ddi_ui::state::room::set_development(ddi_ui::state::room::Development {
        cpus,
        ..ddi_ui::state::room::development()
    });
    discard();
}

/// TESTING ONLY: the practice room there is forgotten, and those this
/// thread makes from now on ([`current`]) draw their CPUs (the roster,
/// each one's seed, so their play and the stage's battle) from `seed`
/// rather than from the time they are made, so a stage played in a test
/// is the same in every run (the development switch's CPUs beyond the
/// cap, [`develop`], drawn from it too).
pub fn seed_for_tests(seed: u64) {
    TEST_SEED.set(Some(seed));
    discard();
}

/// TESTS AND TOOLS ONLY: the practice rooms this thread makes from now on
/// are made at `clock`'s time (ms since the epoch), the clock the caller
/// ticks the UI on (the README's animation, on a fixed clock), rather
/// than the system's; the practice room there is forgotten.
pub fn clock_for_tests(clock: Rc<dyn Fn() -> u64>) {
    TEST_CLOCK.with_borrow_mut(|c| *c = Some(clock));
    discard();
}

/// Leave room: forgotten; the next visit makes a new one.
pub fn discard() {
    ROOM.with(|r| r.borrow_mut().take());
}

/// The multiplayer home (`crate::online`): CPU practice opens the
/// practice room; New room signs in (the system browser) and makes an
/// online room; the invite field opens an invite's page. Its songs come
/// from `songs` (the library), else from the sample songs.
pub fn home(env: &Env, songs: Option<Rc<Songs>>, sound: Option<SharedPlayer>) -> Home {
    Home::new(
        env.clone(),
        crate::online::current(),
        online_shell(env, false, songs, sound),
    )
}

/// An invite's page (`--join`, or the home's invite field).
pub fn invite(
    env: &Env,
    invite: String,
    songs: Option<Rc<Songs>>,
    sound: Option<SharedPlayer>,
) -> OnlineScreen {
    OnlineScreen::new(
        env.clone(),
        crate::online::current(),
        OnlinePage::Invite(invite),
        online_shell(env, true, songs, sound),
    )
}

/// The multiplayer pages' calls (`invite_page`: an invite's, which gives
/// its place to the room or the audience it opens).
fn online_shell(
    env: &Env,
    invite_page: bool,
    songs: Option<Rc<Songs>>,
    sound: Option<SharedPlayer>,
) -> OnlineShell {
    let e = env.clone();
    Rc::new(move |call, cx| match call {
        OnlineCall::Practice => cx.push(room_screen(&e, songs.clone(), sound.clone())),
        OnlineCall::EnterRoom(id) => {
            // A joined invite's page gives its place to the room.
            if invite_page {
                cx.close(false);
            }
            cx.push(online_room_screen(&e, &id, songs.clone(), sound.clone()));
        }
        OnlineCall::OpenInvite(token) => cx.push(invite(&e, token, songs.clone(), sound.clone())),
        OnlineCall::Watch { link, ticket } => {
            // The invite's page gives its place to the audience's.
            if invite_page {
                cx.close(false);
            }
            let play = songs.as_ref().map(|s| s.play.clone());
            cx.push(audience_screen(&e, &link, Some(ticket), play));
        }
        // Desktop's sound needs no gesture.
        OnlineCall::WatchPressed => {}
        OnlineCall::Redirect(r) => redirect(&r),
        OnlineCall::Leave => cx.close(true),
    })
}

/// A room watched with its audience (`docs/plans/multiplayer-audience.md`):
/// its page between stages, its stages' songs read from the room's share.
pub fn audience_screen(
    env: &Env,
    link: &str,
    ticket: Option<String>,
    play: Option<Rc<RefCell<Option<crate::play::Request>>>>,
) -> ddi_ui::screens::audience::AudienceScreen {
    use ddi_ui::screens::audience::{AudienceCall, AudienceScreen};
    let audience = crate::online::audience(link, ticket);
    let a = audience.clone();
    AudienceScreen::new(
        env.clone(),
        audience,
        Rc::new(move |call, cx| match call {
            AudienceCall::Prepare(job) => prepare_audience(job),
            // Watched over the audience's page through the play host: its
            // prompt counting down, the spectator view, then back to the
            // page (no results of its own: the page shows the stage's).
            AudienceCall::Watch(order) => {
                hand_to_play(&play, *order, StageRoom::audience(a.clone()), "audience");
            }
            // Desktop's sound needs no press.
            AudienceCall::WatchPressed => {}
            AudienceCall::Redirect(r) => redirect(&r),
            AudienceCall::Leave => {
                crate::online::discard_audience();
                cx.close(true);
            }
        }),
    )
}

/// Desktop signs in in the system browser.
fn redirect(r: &Redirect) {
    if let Redirect::Browser(url) = r
        && let Err(e) = crate::os::open_url(url)
    {
        ddi_log::warn!(target: "ddi::online", error = %e, "the browser did not open");
    }
}

/// Leave room's own: the room forgotten, the screen closed.
type CloseFn = Rc<dyn Fn(bool, &mut Cx)>;

/// The room's shell calls every room screen makes (song select, the
/// stage's prompt): its songs prepared (practice: read from the library;
/// online: the library or the room's share), uploaded (online), and a
/// stage's prompt opened over the room through `play` (the play host's
/// request). `songs`: whether there is a library (the sample songs have
/// no charts to read).
fn room_shell(
    room: SharedRoom,
    library: bool,
    play: Option<Rc<RefCell<Option<crate::play::Request>>>>,
    close: CloseFn,
) -> RoomShell {
    // A song added to the room's list is held to a shared song's bounds
    // first (`check_song`); the sample songs have no charts to read.
    room.borrow_mut().check_songs(library);
    Rc::new(move |call, cx| match call {
        RoomCall::Leave => cx.close(true),
        RoomCall::Discard => close(true, cx),
        RoomCall::Redirect(r) => redirect(&r),
        RoomCall::Prepare(job) if room.borrow().is_online() => prepare_online(&room, job),
        RoomCall::Prepare(job) => prepare_library(&room, &job, library, None),
        RoomCall::Upload(job) => upload(*job),
        RoomCall::Preload(job) => preload(job),
        // On a thread of its own, answered through the room's inbox
        // (round R4: a pack's all read and parsed in one frame); where
        // nothing reads an inbox (no online room), here as before.
        RoomCall::CheckSong(song) => {
            let song = match news() {
                Some(tx) => {
                    let asked = CHECKER.with_borrow_mut(|c| {
                        c.get_or_insert_with(|| Checker::new(check_song)).ask(song, tx)
                    });
                    match asked {
                        Ok(()) => return,
                        // Its thread gone: made again with the next.
                        Err(song) => {
                            CHECKER.with_borrow_mut(|c| *c = None);
                            song
                        }
                    }
                }
                None => song,
            };
            let result = check_song(&song.id);
            room.borrow_mut().song_checked(&song, result);
        }
        // Its prompt over the room (`crate::play::host`): Ready, the
        // play, its results; its outcome reported before them. The sample
        // songs (no library) have no play.
        RoomCall::PlayStage(order) => {
            hand_to_play(&play, *order, StageRoom::member(room.clone()), "room");
        }
    })
}

/// Stage `order` of `room` handed to the play host through `play` (its
/// prompt over the screens), where there is a library to play it from
/// (`what` names the caller in the log).
fn hand_to_play(
    play: &Option<Rc<RefCell<Option<crate::play::Request>>>>,
    order: ddi_ui::state::room::StageOrder,
    room: StageRoom,
    what: &str,
) {
    match play {
        Some(slot) => *slot.borrow_mut() = Some(crate::play::Request::stage(order, room)),
        None => ddi_log::warn!(
            target: "ddi::room",
            what,
            stage = order.number,
            "no library to play the stage from"
        ),
    }
}

/// The shell a stage's prompt runs the room through meanwhile (its songs
/// prepared and shared; it opens no other prompt).
pub fn prompt_shell(room: &SharedRoom) -> RoomShell {
    room_shell(room.clone(), true, None, Rc::new(|_, _| {}))
}

/// An online room (`crate::online::room`): its song select (M7b). Back
/// and Leave room both leave it (asked first where leaving costs
/// something, `ddi_ui::screens::room::ask_leave`): the room is told and
/// forgotten, then the home. Sign in again opens the browser. The host's picks and resting song are uploaded as
/// the room's shares, each member prepares the stage's song from its
/// library or the share, and a stage's prompt opens over the room.
pub fn online_room_screen(
    env: &Env,
    id: &str,
    songs: Option<Rc<Songs>>,
    sound: Option<SharedPlayer>,
) -> SelectScreen {
    let room = crate::online::room(id);
    let play = songs.as_ref().map(|s| s.play.clone());
    online_room_screen_for(env, room, songs, sound, play)
}

/// [`online_room_screen`] over room client `room` (the run's, or a
/// test's over the room model's fake room), its stages played through
/// `play` (the play host's request).
pub fn online_room_screen_for(
    env: &Env,
    room: SharedRoom,
    songs: Option<Rc<Songs>>,
    sound: Option<SharedPlayer>,
    play: Option<Rc<RefCell<Option<crate::play::Request>>>>,
) -> SelectScreen {
    let close: CloseFn = Rc::new(|cancel, cx| {
        crate::online::discard();
        // The songs fetched for it let go (`crate::sources::rooms`).
        crate::sources::rooms::release_all();
        cx.close(cancel);
    });
    let shell = room_shell(room.clone(), songs.is_some(), play, close);
    select(env, room, songs.as_ref(), sound, shell)
}

/// The practice room's song select (M7b: the room's main view): Back to
/// the home (the room kept between matches; with a match running,
/// forgotten with its match, never asked), Leave room forgets it first, a
/// stage played through the library's play call.
pub fn room_screen(
    env: &Env,
    songs: Option<Rc<Songs>>,
    sound: Option<SharedPlayer>,
) -> SelectScreen {
    let play = songs.as_ref().map(|s| s.play.clone());
    room_screen_with(env, songs, sound, play)
}

/// [`room_screen`], its stages played through `play` (the play host's
/// request; tests give their own).
pub fn room_screen_with(
    env: &Env,
    songs: Option<Rc<Songs>>,
    sound: Option<SharedPlayer>,
    play: Option<Rc<RefCell<Option<crate::play::Request>>>>,
) -> SelectScreen {
    let close: CloseFn = Rc::new(|cancel, cx| {
        discard();
        cx.close(cancel);
    });
    let shell = room_shell(current(), songs.is_some(), play, close);
    select(env, current(), songs.as_ref(), sound, shell)
}

/// The library's songs checked before they are added to the room's list
/// ([`check_song`]): one thread, a song at a time in the order asked
/// (bounded: one thread whatever the pack's size, never the window's),
/// each answer to the asking room's inbox.
struct Checker {
    jobs: Sender<(Box<ddi_ui::screens::data::SongEntry>, NewsTx)>,
}

type Check = fn(&str) -> Result<(), ddi_ui::state::room::limits::Limit>;

impl Checker {
    fn new(check: Check) -> Checker {
        let (jobs, rx) = channel::<(Box<ddi_ui::screens::data::SongEntry>, NewsTx)>();
        let spawned = std::thread::Builder::new()
            .name("ddi-room-checks".into())
            .spawn(move || {
                for (song, tx) in rx {
                    let result = check(&song.id);
                    let _ = tx.0.send(ShellNews::SongChecked { song, result });
                }
            });
        if let Err(e) = spawned {
            ddi_log::warn!(target: "ddi::room", error = %e, "no thread for the songs' checks");
        }
        Checker { jobs }
    }

    /// `song` checked on the thread, its answer to `tx`; given back where
    /// the thread is gone (or never started).
    fn ask(
        &self,
        song: Box<ddi_ui::screens::data::SongEntry>,
        tx: NewsTx,
    ) -> Result<(), Box<ddi_ui::screens::data::SongEntry>> {
        self.jobs.send((song, tx)).map_err(|e| (e.0).0)
    }
}

/// Library song `id` held to the bounds a song shared with a room is
/// held to on the others' devices, before it is added to the room's list
/// (decision 4 of 2026-12-08): its chart file read as a play reads it.
/// One that cannot be read is let through: its upload says why.
fn check_song(id: &str) -> Result<(), ddi_ui::state::room::limits::Limit> {
    let Some((files, entry)) = crate::play::load::Files::of(id) else {
        return Ok(());
    };
    let Ok(bytes) = files.read(&entry.chart) else {
        return Ok(());
    };
    use ddi_ui::state::room::limits::library_song_limit;
    // Its file first, then its charts once read.
    library_song_limit(&entry.chart, &bytes, None)?;
    let song = crate::play::load::read_chart(id).ok();
    library_song_limit(&entry.chart, &bytes, song.as_ref())
}

/// Prepares a stage's song from the library (practice's, and an online
/// room's without a share): its chart read (as a play reads it), the
/// CPUs' plan checked and what live play needs where the room plays live,
/// then `check` (a bot's); the room told it loaded or why not. Without a
/// library (`library`: the sample songs) a song not found has no chart:
/// prepared at once.
fn prepare_library(room: &SharedRoom, job: &LoadJob, library: bool, check: Option<&SongCheck>) {
    let result = match crate::play::load::read_chart(&job.song) {
        Ok(song) => prepare_stage(job, &song, &mut |e| {
            ddi_log::warn!(
                target: "ddi::room",
                song = %ddi_ui::said::song(&job.song),
                error = %e,
                "the stage's song was not prepared"
            )
        })
        .and_then(|prepared| {
            if let Some(check) = check {
                check(job, song, prepared.index)?;
            }
            Ok(prepared.live)
        }),
        // A sample song (no library): nothing to read.
        Err(ddi_ui::screens::failures::LoadFailure::NoSong) if !library => Ok(None),
        Err(e) => {
            ddi_log::warn!(
                target: "ddi::room",
                song = %ddi_ui::said::song(&job.song),
                error = %ddi_session::said::load_failure(&e),
                "the stage's song is unreadable"
            );
            Err(LoadProblem::Unreadable)
        }
    };
    room.borrow_mut().finish_load_live(job, result);
}

/// The room's song select over the library (`songs`; the sample songs
/// without one): previews as song select's, Back to the home; it moves no
/// singleplayer place.
fn select(
    env: &Env,
    room: SharedRoom,
    songs: Option<&Rc<Songs>>,
    sound: Option<SharedPlayer>,
    shell: RoomShell,
) -> SelectScreen {
    let Some(songs) = songs else {
        return ddi_ui::screens::sample::room_screen(env, room.clone()).with_room(room, shell);
    };
    // The room's song select has a place of its own, for the run
    // (`ddi_ui::state::place::ROOM_KEY`): a new room starts where the last
    // one was, the first where singleplayer's is.
    let place = Rc::new(RefCell::new(MenuPlace::load_room()));
    // An online room's: its My songs fed again as the library and the
    // songs fetched in this run change (`crate::sources::rooms`, stage 3
    // of `docs/plans/source-plugins.md`), and those it lists kept for it.
    let online = room.borrow().is_online();
    let feed = ddi_ui::screens::select::SharedFeed::default();
    let data = if online {
        songs.feed_room(&feed, &place);
        crate::sources::rooms::watch(&room);
        songs.room_data_at(&place.borrow())
    } else {
        songs.data_at(&place.borrow())
    };
    // Options and Calibrate (the footer's links) over the room, as from
    // singleplayer's song select: back on it where it was.
    // Settings opens on This room from the room (round ST3).
    let open = crate::songs::open_fn_in(songs, sound.clone(), Some(room.clone()));
    let songs = songs.clone();
    let shown = env.clone();
    // Asked each time: a source switched on or off since (Options →
    // Plugins) is followed at once.
    let finding = {
        let songs = Rc::downgrade(&songs);
        Rc::new(move || online && songs.upgrade().is_some_and(|s| s.finding()))
    };
    let finding_offered = finding.clone();
    let r = room.clone();
    let calls: ddi_ui::screens::select::ShellFn = Rc::new(move |call, cx| match call {
        SelectCall::Open(what) if what == "calibrate" => {
            cx.push(crate::calibrate::menu(&shown, &songs, sound.clone()));
        }
        // Find songs to add (the room's More, while a song source is on):
        // what it finds added to the room's list without importing it.
        SelectCall::Open(what) if what == "find-songs" && finding() => {
            cx.push(crate::sources::find::screen(
                &shown,
                &songs,
                sound.clone(),
                Some(r.clone()),
            ));
        }
        SelectCall::Leave => {
            if let Some(sound) = &sound {
                sound.borrow_mut().pause();
            }
            cx.close(true);
        }
        call @ (SelectCall::Selected { .. } | SelectCall::Volume(_) | SelectCall::Shown(_)) => {
            songs.call(call, sound.as_ref(), cx)
        }
        // Moving no singleplayer place or style.
        SelectCall::Place(p) => {
            ddi_ui::state::place::apply_room(&p, &mut place.borrow_mut());
            songs.warm_shown(&p, &Settings::cached());
        }
        _ => {}
    });
    // The pick is the room's: the room's place keeps it selected.
    SelectScreen::new(
        env.clone(),
        data,
        None,
        Rc::new(|song, chart, _, _| ddi_ui::state::place::room_picked(&song.id, chart.index)),
        open,
    )
    .with_shell(calls, feed)
    .with_finding_by(finding_offered)
    .with_room(room, shell)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ddi_ui::screens::data::SongEntry;
    use ddi_ui::state::room::limits::Limit;
    use std::sync::Mutex;
    use std::thread::ThreadId;

    /// The threads [`record`] ran on.
    static RAN_ON: Mutex<Vec<ThreadId>> = Mutex::new(Vec::new());

    /// A check that says where it ran: every third song over a bound.
    fn record(id: &str) -> Result<(), Limit> {
        RAN_ON.lock().unwrap().push(std::thread::current().id());
        match id.trim_start_matches("song-").parse::<u32>() {
            Ok(n) if n % 3 == 0 => Err(Limit::Bytes),
            _ => Ok(()),
        }
    }

    /// Round R4 (B1): a pack's checks are not run on the thread asking
    /// (the window's), however many: none of 40 there, all on one thread
    /// of their own, each answered through the room's inbox in the order
    /// asked.
    #[test]
    fn a_packs_checks_run_off_the_window_on_one_thread() {
        let (tx, mut inbox) = news_inbox();
        let checker = Checker::new(record);
        let me = std::thread::current().id();
        for n in 0..40 {
            let song = SongEntry {
                id: format!("song-{n}"),
                ..SongEntry::default()
            };
            checker.ask(Box::new(song), tx.clone()).unwrap();
        }
        let mut answers = Vec::new();
        // Until all are answered (a backstop of 30 s should none come).
        for _ in 0..30_000 {
            answers.extend(inbox());
            if answers.len() >= 40 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        let said: Vec<(String, bool)> = answers
            .into_iter()
            .filter_map(|n| match n {
                ShellNews::SongChecked { song, result } => Some((song.id, result.is_ok())),
                _ => None,
            })
            .collect();
        let expected: Vec<(String, bool)> =
            (0..40).map(|n| (format!("song-{n}"), n % 3 != 0)).collect();
        assert_eq!(said, expected);
        let ran = RAN_ON.lock().unwrap().clone();
        assert_eq!(ran.len(), 40);
        assert!(!ran.contains(&me), "a check ran on the asking thread");
        assert!(ran.iter().all(|t| *t == ran[0]), "one thread for them all");
    }
}
