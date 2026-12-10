//! A room as records (round LG3, `docs/plans/logging.md`, "A room's
//! records"): what a developer needs to follow a room from its records
//! alone, at `ddi::room`, the same from both shells since the room client
//! says them. State changes only, never a frame, a live batch or a
//! moment. Never a person's name, login or id, a member's id, chat, an
//! invite, a room's, a share's or a song's id, a ticket, a grant or a
//! session, a song's title, file or key: the room's own counts, a stage's
//! place in its match, a song entry's number in the room's list, and
//! what happened by its kind.

use ddi_room::client_stats::Ending;
use ddi_room::{
    Event, LinkState, Loading, ParticipantId, RoomState, StageId, TicketProblem,
};
use serde::Serialize;

use super::{LoadProblem, Refusal, Sharing, SharingProblem};

/// A value's variant as serde names it (`not_picker`, `available`), its
/// payload left out: what a record carries of a refusal, a reason, a
/// status, whose payloads may name a person.
pub fn kind<T: Serialize>(v: &T) -> String {
    match serde_json::to_value(v) {
        Ok(serde_json::Value::String(s)) => s,
        Ok(serde_json::Value::Object(m)) => m.keys().next().cloned().unwrap_or_default(),
        _ => String::new(),
    }
}

/// A link's state in a word or two.
pub fn link_word(l: LinkState) -> &'static str {
    match l {
        LinkState::Joining => "joining",
        LinkState::Connected => "connected",
        LinkState::Reconnecting { .. } => "reconnecting",
        LinkState::SignInAgain => "sign in again",
        LinkState::SignInToEnter => "sign in to enter",
        LinkState::NotAMember => "not a member",
        LinkState::Closed => "closed",
        LinkState::Left => "left",
        LinkState::OpenedElsewhere => "opened elsewhere",
        LinkState::UpdateRequired => "update required",
        LinkState::ServerBehind { .. } => "server behind",
        LinkState::Kicked => "removed",
        LinkState::NotAdmitted => "not admitted",
    }
}

/// How a socket ended: its close code (0 where none came), and how.
fn ending(e: Option<Ending>) -> (u16, &'static str) {
    match e {
        Some(Ending::Closed(code)) => (code, "closed"),
        Some(Ending::KeepAliveDead) => (0, "keep-alive unanswered"),
        Some(Ending::Restarted) => (0, "started over"),
        None => (0, "none"),
    }
}

/// The link went from `was` to `now`: its try's number and wait where it
/// tries again, how the last socket ended (`ending`) where it ended one.
pub fn link(was: LinkState, now: LinkState, last: Option<Ending>, wait_ms: Option<u64>) {
    let (close, how) = ending(last);
    let (state, from) = (link_word(now), link_word(was));
    match now {
        LinkState::Joining | LinkState::Connected => {
            ddi_log::info!(target: "ddi::room", state, from, "the room's link")
        }
        LinkState::Reconnecting { attempt } | LinkState::ServerBehind { attempt } => {
            ddi_log::info!(
                target: "ddi::room",
                state,
                from,
                attempt,
                wait_ms = wait_ms.unwrap_or(0),
                close,
                how,
                "the room's link"
            )
        }
        _ => ddi_log::info!(target: "ddi::room", state, from, close, how, "the room's link ended"),
    }
}

/// A ticket asked of the server (`audience`: an audience seat's join).
pub fn ticket_asked(audience: bool) {
    ddi_log::info!(target: "ddi::room", audience, "a ticket asked");
}

/// A ticket's answer: had, or why not (a member's [`ticket_problem`], an
/// audience seat's the server's code).
pub fn ticket(answer: Result<(), &str>) {
    match answer {
        Ok(()) => ddi_log::info!(target: "ddi::room", "a ticket had"),
        Err(problem) => ddi_log::info!(target: "ddi::room", problem, "a ticket refused"),
    }
}

/// Why a member's ticket could not be had, in a word or two.
pub fn ticket_problem(p: TicketProblem) -> &'static str {
    match p {
        TicketProblem::SignedOut => "signed out",
        TicketProblem::NotAMember => "not a member",
        TicketProblem::NotAdmitted => "not admitted",
        TicketProblem::RoomClosed => "room closed",
        TicketProblem::UpdateRequired => "update required",
        TicketProblem::ServerBehind => "server behind",
        TicketProblem::Unreachable => "unreachable",
    }
}

/// An answer of the server's refused for its room model (round R2's
/// check both ways): this game too old (`update_required`), or the
/// server behind it.
pub fn model(code: &str, status: u16) {
    if code == ddi_room::UPDATE_REQUIRED {
        ddi_log::warn!(target: "ddi::room", status, "the server asks for a newer game");
    } else if code == ddi_room::SERVER_BEHIND {
        ddi_log::warn!(target: "ddi::room", status, "the server is behind this game");
    }
}

/// Something asked of the room was refused, or not sent for a reason of
/// this device's: by its kind alone.
pub fn refused(r: &Refusal) {
    let (refusal, why) = refusal_words(r);
    ddi_log::info!(target: "ddi::room", refusal, why, "a command was refused");
}

/// The stage's outcome reported (`ddi_session::battle::report_outcome`)
/// and refused: one record (round S6C; before, the room client's "a
/// command was refused" and then each shell's this), the client's own
/// record left out ([`super::RoomClient::saying_refusal`]).
pub fn outcome_refused(r: &Refusal) {
    let (refusal, why) = refusal_words(r);
    ddi_log::warn!(target: "ddi::room", refusal, why, "the stage's outcome was refused");
}

/// The player's forfeit (a stage's prompt left once it was on,
/// `ddi_session::battle::leave_prompt`) refused: one record, as
/// [`outcome_refused`].
pub fn forfeit_refused(r: &Refusal) {
    let (refusal, why) = refusal_words(r);
    ddi_log::warn!(target: "ddi::room", refusal, why, "the forfeit was refused");
}

/// A practice's stage left at its prompt, the CPUs' play out failing
/// (`error`: the engine's words of why): the match stopped.
pub fn prompt_lost(stage: u16, error: &str) {
    ddi_log::warn!(target: "ddi::room", stage, error = %error, "the stage's prompt was left");
}

/// A song this device was uploading for the room not shared: a song of
/// the room's list (`entry`), else stage `stage`'s; `error` as the
/// shell's `said` gives a share's (`ddi_session::said::share_error`).
/// Both shells' one record (round S6C).
pub fn upload_failed(
    entry: Option<ddi_room::RoomSongId>,
    stage: ddi_room::StageId,
    error: &crate::said::Said,
) {
    match entry {
        Some(song) => ddi_log::warn!(
            target: "ddi::room",
            song = %song,
            error = %error,
            "the room's song was not shared"
        ),
        None => ddi_log::warn!(
            target: "ddi::room",
            stage = %stage,
            error = %error,
            "the stage's song was not shared"
        ),
    }
}

/// The stage's song (`song`, its library id or the room's share's
/// song, said by [`crate::said::song`]) not prepared: `error` as the
/// shell's `said` gives it. Both shells' one record (round S6C).
pub fn song_unprepared(song: &str, error: &crate::said::Said) {
    ddi_log::warn!(
        target: "ddi::room",
        song = %crate::said::song(song),
        error = %error,
        "the stage's song was not prepared"
    );
}

/// A command the room refused after it was sent (an online room's answer
/// come later).
pub fn rejected(r: &ddi_room::Rejection) {
    ddi_log::info!(target: "ddi::room", refusal = "room", why = kind(r), "a command was refused");
}

/// A refusal in words a record may carry: where it came from and its
/// kind, never a payload (a rejection's names a member).
pub fn refusal_words(r: &Refusal) -> (&'static str, String) {
    match r {
        Refusal::Room(rejection) => ("room", kind(rejection)),
        Refusal::Chart(u) => ("chart", format!("{u:?}")),
        Refusal::Load(p) => ("load", p.code().to_string()),
        Refusal::Preparing => ("preparing", String::new()),
        Refusal::OverLimit(l) => ("over limit", format!("{l:?}")),
        Refusal::OverLimits { first, songs } => ("over limits", format!("{first:?}, {songs} songs")),
    }
}

/// Stage `stage`'s place in its match (from 1), 0 where it has none.
pub fn number(state: &RoomState, stage: StageId) -> usize {
    state
        .current
        .as_ref()
        .and_then(|m| m.stage_index(stage))
        .map_or(0, |i| i + 1)
}

/// The room's events as this device saw them committed: a stage's flow,
/// what of it is this device's own (`me`), the match's start and end.
/// `state` is the room after them; `room_now` the room's clock where this
/// device knows it (an online room's), for a start's lead.
pub fn events(events: &[Event], me: ParticipantId, state: &RoomState, room_now: Option<u64>) {
    for e in events {
        event(e, me, state, room_now);
    }
}

fn event(e: &Event, me: ParticipantId, state: &RoomState, room_now: Option<u64>) {
    let n = |s: &StageId| number(state, *s);
    match e {
        Event::MatchStarted {
            humans,
            cpus,
            playlist,
            ..
        } => ddi_log::info!(
            target: "ddi::room",
            players = humans.len(),
            cpus = cpus.len(),
            stages = playlist.len(),
            "the match started"
        ),
        Event::ContentChosen { stage, content } => ddi_log::info!(
            target: "ddi::room",
            stage = n(stage),
            chosen = content.is_some(),
            "a stage's song chosen"
        ),
        Event::ContentStatusChanged { stage, status, .. } => ddi_log::info!(
            target: "ddi::room",
            stage = n(stage),
            status = kind(status),
            "a stage's song"
        ),
        Event::LoadingChanged {
            stage,
            participant,
            loading,
        } if *participant == me => match loading {
            Loading::Loaded => ddi_log::info!(target: "ddi::room", stage = n(stage), "the stage loaded"),
            Loading::Failed { code } => ddi_log::warn!(
                target: "ddi::room",
                stage = n(stage),
                problem = LoadProblem::from_code(code).map_or("other", LoadProblem::code),
                "the stage did not load"
            ),
            Loading::Retrying => {
                ddi_log::info!(target: "ddi::room", stage = n(stage), "the stage's song tried again")
            }
            Loading::NotStarted | Loading::Loading { .. } => {}
        },
        Event::ReadyChanged {
            stage,
            participant,
            ready,
        } if *participant == me => {
            ddi_log::info!(target: "ddi::room", stage = n(stage), ready, "ready")
        }
        Event::EnteredLate { stage, participant } if *participant == me => {
            ddi_log::info!(target: "ddi::room", stage = n(stage), "entered the stage late")
        }
        Event::StartCommitted {
            stage,
            lineup,
            sat_out,
            start_at,
            song_zero_at,
        } => {
            // Only where this device knows the room's clock (practice's,
            // a live room's): none said otherwise.
            let lead_ms = room_now.map(|now| start_at.0 as i64 - now as i64);
            ddi_log::info!(
                target: "ddi::room",
                stage = n(stage),
                players = lineup.len(),
                sat_out = sat_out.len(),
                playing = lineup.contains(&me),
                why_not = sat_out
                    .iter()
                    .find(|(p, _)| *p == me)
                    .map_or(String::new(), |(_, why)| kind(why)),
                lead_ms,
                song_zero_ms = song_zero_at.map_or(0, |z| z.0 as i64 - start_at.0 as i64),
                "the start committed"
            )
        }
        Event::StartCanceled { stage, reason } => ddi_log::info!(
            target: "ddi::room",
            stage = n(stage),
            reason = kind(reason),
            "the start canceled"
        ),
        Event::OutcomeReported {
            stage,
            participant,
            run,
            ..
        } if *participant == me => ddi_log::info!(
            target: "ddi::room",
            stage = n(stage),
            run = kind(run),
            "the run reported"
        ),
        Event::SongEnded { stage } => {
            ddi_log::info!(target: "ddi::room", stage = n(stage), "the stage's song ended")
        }
        Event::StageConfirmed { stage, result } => ddi_log::info!(
            target: "ddi::room",
            stage = n(stage),
            starters = result.placements.len(),
            "the stage confirmed"
        ),
        Event::OutForMatch { participants } if participants.contains(&me) => {
            ddi_log::info!(target: "ddi::room", "out for the match")
        }
        Event::MatchInterrupted { reason } => {
            ddi_log::warn!(target: "ddi::room", reason = kind(reason), "the match interrupted")
        }
        Event::MatchClosed { ending } => {
            ddi_log::info!(target: "ddi::room", ending = kind(ending), "the match closed")
        }
        Event::PickerChanged { picker } => ddi_log::info!(
            target: "ddi::room",
            mine = *picker == Some(me),
            anyone = picker.is_some(),
            "the pick changed hands"
        ),
        Event::RoomClosed { reason } => {
            ddi_log::info!(target: "ddi::room", reason = kind(reason), "the room closed")
        }
        Event::MemberRemoved { participant, .. } if *participant == me => {
            ddi_log::info!(target: "ddi::room", "removed from the room")
        }
        _ => {}
    }
}

/// A stage's prompt left on this device: a forfeit where its stage had
/// started, else withdrawn.
pub fn prompt_left(state: &RoomState, stage: StageId, forfeit: bool) {
    let n = number(state, stage);
    if forfeit {
        ddi_log::info!(target: "ddi::room", stage = n, "the stage forfeited");
    } else {
        ddi_log::info!(target: "ddi::room", stage = n, "the stage's prompt left");
    }
}

/// What an upload under a grant is for: a stage (its place in its
/// match), an entry of the room's list (its number there), or the
/// picker's resting song shared ahead.
#[derive(Clone, Copy, Debug)]
pub enum Upload {
    Stage(usize),
    Entry(u64),
    Spotlight,
}

/// An upload under a grant moved on to `now` (`renewed`: its grant
/// expired and is asked for again): its grant answered (an upload
/// started, the song shared before, the grant refused by its code), the
/// upload done or failed by its kind.
pub fn sharing(what: Upload, now: &Sharing) {
    let (upload, n) = match what {
        Upload::Stage(n) => ("stage", n as u64),
        Upload::Entry(n) => ("entry", n),
        Upload::Spotlight => ("spotlight", 0),
    };
    match now {
        Sharing::Asking => {
            ddi_log::info!(target: "ddi::room", upload, n, "an upload's grant asked again")
        }
        Sharing::Uploading { .. } => {
            ddi_log::info!(target: "ddi::room", upload, n, "an upload started")
        }
        Sharing::Sent => ddi_log::info!(target: "ddi::room", upload, n, "an upload done"),
        Sharing::Failed(SharingProblem::Grant(code)) => ddi_log::warn!(
            target: "ddi::room",
            upload,
            n,
            code = code.as_str(),
            "an upload's grant refused"
        ),
        Sharing::Failed(SharingProblem::Upload(e)) => ddi_log::warn!(
            target: "ddi::room",
            upload,
            n,
            error = %crate::said::share_error(e),
            "an upload failed"
        ),
    }
}

/// A listed song downloaded ahead (`room-preload-v1`), at `debug`:
/// started.
pub fn ahead_started(entry: u64, listing: bool) {
    ddi_log::debug!(target: "ddi::room", entry, listing, "a song ahead: started");
}

/// A listed song downloaded ahead, ended: its bytes and time, or why not.
pub fn ahead_ended(entry: u64, listing: bool, result: Result<(u64, u64), &'static str>) {
    match result {
        Ok((bytes, ms)) => {
            ddi_log::debug!(target: "ddi::room", entry, listing, bytes, ms, "a song ahead: done")
        }
        Err(problem) => {
            ddi_log::debug!(target: "ddi::room", entry, listing, problem, "a song ahead: not done")
        }
    }
}

/// An audience seat's state changed (its words: joining, watching,
/// reconnecting with the try's number and wait, refused or ended by
/// their kind).
pub fn seat(state: &str, why: &str, attempt: u32, wait_ms: u64) {
    ddi_log::info!(target: "ddi::room", state, why, attempt, wait_ms, "the audience seat");
}

#[cfg(test)]
mod tests {
    use super::*;
    use ddi_room::Millis;

    /// A start's lead from the room's clock where this device knows it,
    /// and none where it does not.
    #[test]
    fn a_starts_lead_where_the_rooms_clock_is_known() {
        let cap = ddi_log::testing::capture("info");
        let clock = ddi_room::ManualClock::new(1_000);
        let server = ddi_room::fake::FakeServer::hosted(
            "R",
            ddi_room::Identity::new("dev:a"),
            "a",
            ddi_room::RoomPolicy::default(),
            clock,
        );
        let me = ParticipantId(1);
        let start = Event::StartCommitted {
            stage: StageId(1),
            lineup: vec![me],
            sat_out: vec![],
            start_at: Millis(5_000),
            song_zero_at: Some(Millis(6_000)),
        };
        events(std::slice::from_ref(&start), me, server.state(), Some(2_000));
        events(&[start], me, server.state(), None);
        let records = cap.take();
        let field = |i: usize, name| records[i].field(name).map(|v| v.to_string());
        assert_eq!(field(0, "lead_ms").as_deref(), Some("3000"));
        assert_eq!(field(0, "song_zero_ms").as_deref(), Some("1000"));
        // No match running: the stage has no place in one.
        assert_eq!(field(0, "stage").as_deref(), Some("0"));
        assert_eq!(field(1, "lead_ms"), None);
    }
}
