//! A battle stage's marks (plan `announcer-revamp`, section 2.23, round
//! MK2; `crate::battle::marks`) in practice stages played to their end:
//! each read from the play's own facts, the highest earned said in
//! cleared's place, cleared where the pack lacks its line, none where a
//! lamp above a plain Clear is told; and the two points the plan left to
//! these tests (shocks pending at the end; a winner played on after
//! their gauge emptied).

use super::step_down::HARD;
use super::*;
use crate::battle::marks::{self, Facts};
use ddi_library::announcer::BattleMark;

const CLEARED: &str = "gameplay cleared";
const KNOCKOUT: &str = "battle mark knockout";
const CLIMBED_BACK: &str = "battle mark climbed back";
const DODGED: &str = "battle mark every shock dodged";
const NEVER: &str = "battle mark never in trouble";
const MARKS: [&str; 4] = [KNOCKOUT, CLIMBED_BACK, DODGED, NEVER];

/// A voice of cleared and the marks but those `without`.
fn voice_without(without: &[&str]) -> crate::announcer::SharedVoice<f64> {
    let folders: Vec<&str> = std::iter::once(CLEARED)
        .chain(MARKS)
        .filter(|f| !without.contains(f))
        .collect();
    voice_of(&folders)
}

/// The end lines said: cleared and the marks, in order.
fn ends_said(s: &PlaySession<FakeAudio, FakeInputs>) -> Vec<String> {
    said_by(s)
        .into_iter()
        .filter(|f| f == CLEARED || f.starts_with("battle mark") || f.starts_with("gameplay lamp"))
        .collect()
}

/// The marks the play earned, as its end read them.
fn facts(s: &PlaySession<FakeAudio, FakeInputs>) -> Facts {
    s.battle().unwrap().mark_facts(&s.player)
}

/// The marks kept as the play's end moment read them (none before it).
fn read_marks(s: &PlaySession<FakeAudio, FakeInputs>) -> Option<Vec<BattleMark>> {
    s.battle()?.marks_read().map(<[_]>::to_vec)
}

fn lamp(s: &PlaySession<FakeAudio, FakeInputs>) -> Option<ddi_engine::rules::ddi::Lamp> {
    s.player.results_brief().ddi.map(|d| d.lamp)
}

/// The stage of `order` autoplayed with `voice` (`bias`: the
/// autoplayer's lateness), `keys` queued: the session at its end.
fn voiced(
    song: &Song,
    order: &StageOrder,
    bias: f64,
    keys: &[(f64, &str, bool)],
    voice: crate::announcer::SharedVoice<f64>,
) -> PlaySession<FakeAudio, FakeInputs> {
    let settings = Settings::default();
    stage_played(song, &settings, order, true, keys, Some(voice), |c| {
        c.auto_bias = bias
    })
}

/// The debug records of the marks at the play's end: the marks earned
/// and the one asked for, by name.
fn records(cap: &ddi_log::testing::Capture) -> Vec<(String, String)> {
    let text = |r: &ddi_log::Record, f: &str| match r.field(f) {
        Some(ddi_log::Value::Str(s)) => s.to_string(),
        other => panic!("{f}: {other:?}"),
    };
    cap.records()
        .iter()
        .filter(|r| r.message == "a stage's marks at the play's end")
        .inspect(|r| {
            assert_eq!(
                (r.level, r.target.as_ref()),
                (ddi_log::Level::Debug, "ddi::announcer")
            )
        })
        .map(|r| (text(r, "earned"), text(r, "asked")))
        .collect()
}

/// An Adaptive practice stage on chart `chart`, `cpus` CPUs at `level`.
fn adaptive(song: &Song, cpus: u16, level: u8, chart: usize) -> StageOrder {
    let mut room = attacks_room(cpus, level);
    let rules = MatchRules {
        charts: ddi_room::Charts::Adaptive,
        easiest: ddi_room::AtEasiest::Out,
        ..room.rules().clone()
    };
    room.save_rules(rules).unwrap();
    let mut now = 0;
    begin_at(song, &mut room, &mut now, chart)
}

/// The host second of song second `t` in every play of a stage (its
/// lead-in), as `s` has it.
fn host_of(s: &PlaySession<FakeAudio, FakeInputs>, t: f64) -> f64 {
    t + 10.0 - s.player.clock().song_time_at_host(HostTime(10.0))
}

/// Knockout, in practice: one of the player's attacks was still active
/// (from its checkpoint to its clearing) when its recipient, a CPU
/// judged on this device, went out; exact. Said in cleared's place
/// (the play an Absolute Dito, whose line is cleared), the highest of
/// the marks earned; a pack without its line says cleared, never a lower
/// mark. One debug record says the marks earned and the one asked for.
#[test]
fn a_knockout_is_said_in_cleared_s_place_and_cleared_where_the_pack_lacks_it() {
    let song = bundled("beatucada");
    let mut practice = attacks_room(7, 1);
    let mut now = 0;
    let order = begin_at(&song, &mut practice, &mut now, HARD);
    let cap = ddi_log::testing::capture("ddi::announcer=debug");
    let s = voiced(&song, &order, 0.0, &[], voice_without(&[]));
    assert_eq!(lamp(&s), Some(ddi_engine::rules::ddi::Lamp::AbsoluteDito));
    let b = s.battle().unwrap();
    let ledger = b.attacks().unwrap().ledger();
    // The attack that knocked out, by the ledger and the CPU's own play.
    let knocked: Vec<_> = ledger
        .attacks()
        .iter()
        .filter(|x| x.sender == order.me)
        .filter(|x| {
            let seat = order
                .cpus
                .iter()
                .position(|c| c.participant == x.recipient)
                .unwrap();
            let out = b.opponent_player(seat).unwrap().gauge_failed_at();
            let from = ledger.checkpoints_us()[x.checkpoint];
            out.is_some_and(|o| (from..=x.clear_us).contains(&ddi_battle_plan::micros(o)))
        })
        .collect();
    assert!(!knocked.is_empty(), "{:?}", ledger.attacks());
    for x in &knocked {
        assert_eq!(
            x.state,
            ddi_room::attacks::AttackState::Expired,
            "its recipient out"
        );
    }
    let f = facts(&s);
    assert!(marks::knockout(&f.sent), "{f:?}");
    let earned = marks::earned(&f);
    assert_eq!(earned[0], BattleMark::Knockout, "{earned:?}");
    assert_eq!(ends_said(&s), [KNOCKOUT]);
    assert_eq!(
        records(&cap),
        [(marks::names(&earned), "knockout".to_string())]
    );
    // A pack without the knockout's line: cleared, not the next mark.
    let s = voiced(&song, &order, 0.0, &[], voice_without(&[KNOCKOUT]));
    assert_eq!(ends_said(&s), [CLEARED]);
    drop(cap);
}

/// The stage of `order` autoplayed, but nothing pressed from host second
/// `from` until the player's first step (down); then autoplayed again on
/// the chart stepped to. The session at its end.
fn dipped(
    song: &Song,
    order: &StageOrder,
    from: f64,
    voice: crate::announcer::SharedVoice<f64>,
) -> PlaySession<FakeAudio, FakeInputs> {
    let (mut s, clock) = stage_session(song, order, true, &[]);
    s.set_voice(voice);
    let mut kept: Option<AutoPlay> = None;
    let mut dipped = false;
    loop {
        *clock.borrow_mut() += 1.0 / 60.0;
        let now = *clock.borrow();
        if !dipped && kept.is_none() && now >= from {
            assert!(s.player.steps().is_empty(), "no step before the dip");
            kept = s.auto.take();
        }
        if let Some(mut a) = kept.take_if(|_| !s.player.steps().is_empty()) {
            dipped = true;
            let heard = s.player.clock().heard_now(HostTime(now));
            a.events = ddi_engine::autoplay::script(s.player.judge().notes(), a.bias);
            a.next = a.events.partition_point(|p| p.press < heard + 0.05);
            s.auto = Some(a);
        }
        let (_, event) = s.tick(HostTime(now));
        if event.is_some() {
            break;
        }
        assert!(now < 400.0, "the stage never ended");
    }
    assert!(dipped, "the player stepped down");
    s
}

/// Climbed back, under Adaptive: on Hard, nothing pressed from the 20th
/// second until the life runs out (a step down to Medium), then played
/// again: up to Hard, then Challenge. The play ends above where it
/// started, on a plain Clear (the misses' breaks): climbed back, said.
#[test]
fn climbed_back_is_a_step_down_then_up_to_the_start_or_above() {
    let song = bundled("beatucada");
    let order = adaptive(&song, 3, 8, HARD);
    let s = dipped(&song, &order, 20.0, voice_without(&[]));
    assert_eq!(lamp(&s), Some(ddi_engine::rules::ddi::Lamp::Clear));
    let steps: Vec<bool> = s.player.steps().iter().map(|st| st.up).collect();
    assert_eq!(steps, [false, true, true]);
    let f = facts(&s);
    let climb = f.climb.clone().expect("Adaptive");
    assert_eq!(climb.start, 0);
    assert_eq!(climb.steps, [(false, -1), (true, 0), (true, 1)]);
    // The step down emptied the gauge: never in trouble is not given.
    assert_eq!(f.lowest_life, 0.0);
    assert_eq!(
        marks::earned(&f),
        [BattleMark::ClimbedBack, BattleMark::EveryShockDodged]
    );
    assert_eq!(ends_said(&s), [CLIMBED_BACK]);
}

/// Every shock dodged and never in trouble, autoplayed against three
/// eight-star CPUs: every shock in the play avoided, the life never
/// under its start (one half); the higher said. A pack without it says
/// cleared, not never in trouble. Two shocks stepped on (a plain Clear,
/// the life still never under half): never in trouble alone, said. A
/// lamp above Clear (a play a little late, never breaking the combo):
/// its line, no mark, none asked for.
#[test]
fn every_shock_dodged_and_never_in_trouble_and_none_under_a_lamp_above_clear() {
    use ddi_engine::rules::ddi::Lamp;
    let song = bundled("beatucada");
    let mut practice = attacks_room(3, 8);
    let mut now = 0;
    let order = begin_at(&song, &mut practice, &mut now, LONG);
    let cap = ddi_log::testing::capture("ddi::announcer=debug");
    let s = voiced(&song, &order, 0.0, &[], voice_without(&[]));
    assert_eq!(lamp(&s), Some(Lamp::AbsoluteDito));
    let f = facts(&s);
    let shocks = f.shocks.unwrap();
    assert!(
        shocks.avoided >= 4 && shocks.hit == 0 && shocks.pending == 0,
        "{shocks:?}"
    );
    assert_eq!(f.lowest_life, 0.5, "the start's, never under it");
    assert_eq!(
        marks::earned(&f),
        [BattleMark::EveryShockDodged, BattleMark::NeverInTrouble]
    );
    assert_eq!(ends_said(&s), [DODGED]);
    let s = voiced(&song, &order, 0.0, &[], voice_without(&[DODGED]));
    assert_eq!(ends_said(&s), [CLEARED]);
    // Two shocks of the first attack against the player stepped on,
    // each its lane's key 30 ms before it.
    let mines = s.player.hazards().unwrap().mines().to_vec();
    let keys: Vec<(f64, &str, bool)> = mines[..2]
        .iter()
        .flat_map(|m| {
            let key = ["ArrowLeft", "ArrowDown", "ArrowUp", "ArrowRight"][usize::from(m.lane)];
            let at = host_of(&s, m.seconds - 0.03);
            [(at, key, true), (at + 0.06, key, false)]
        })
        .collect();
    let s = voiced(&song, &order, 0.0, &keys, voice_without(&[]));
    assert_eq!(lamp(&s), Some(Lamp::Clear));
    let f = facts(&s);
    assert_eq!(f.shocks.unwrap().hit, 2, "{f:?}");
    assert!(f.lowest_life >= marks::NEVER_IN_TROUBLE_LIFE, "{f:?}");
    assert_eq!(marks::earned(&f), [BattleMark::NeverInTrouble]);
    assert_eq!(ends_said(&s), [NEVER]);
    assert_eq!(records(&cap).len(), 3, "one a play");
    // A little late on every note: a lamp above Clear, its line said
    // (cleared where the pack lacks it, as here), no mark asked for.
    let late = voiced(&song, &order, 0.03, &[], voice_without(&[]));
    let l = lamp(&late).unwrap();
    assert!(l > Lamp::Clear && l != Lamp::AbsoluteDito, "{l:?}");
    assert!(marks::earned(&facts(&late)).contains(&BattleMark::EveryShockDodged));
    assert_eq!(ends_said(&late), [CLEARED]);
    assert_eq!(records(&cap).len(), 3, "no mark asked for under a lamp");
    drop(cap);
}

/// Open point 1 (plan 2.23): shocks can still be pending at the end. A
/// play ends once its chart's notes are judged and a second has passed
/// (`Player::update_at`: `end_time`, `Judge::all_resolved`); its battle
/// shocks are not waited for. Under Adaptive the chart a player is on
/// may end before the stage chart's last attack's shocks: put here as a
/// shock two seconds past the last note of the chart the play ends on
/// (beatucada's charts end too close together, and its last shocks too
/// early, for an attack to do so). The play ends with it pending: every
/// shock dodged is not given; never in trouble still is (an attack
/// reached the field).
#[test]
fn a_shock_still_pending_at_the_end_gives_no_every_shock_dodged() {
    let song = bundled("beatucada");
    let order = adaptive(&song, 3, 8, single_medium(&song));
    let (mut s, clock) = stage_session(&song, &order, true, &[]);
    s.set_voice(voice_without(&[]));
    let mut put = false;
    loop {
        *clock.borrow_mut() += 1.0 / 60.0;
        let now = *clock.borrow();
        let heard = s.player.clock().heard_now(HostTime(now));
        let last = s.player.judge().last_end_seconds().unwrap();
        if !put && heard > last - 2.0 {
            let tick = s
                .player
                .judge()
                .notes()
                .iter()
                .filter(|n| n.judgeable)
                .map(|n| n.note.tick)
                .max()
                .unwrap();
            // Two seconds past the last note (four beats at 120 BPM or
            // faster).
            let mut at = tick;
            while s.player.timing().seconds_at(at) < last + 2.0 {
                at = ddi_chart::Tick(at.0 + 12);
            }
            let shock = ddi_engine::battle::Hazard { tick: at, lane: 0 };
            s.player.add_hazards(&[shock]).expect("put in");
            put = true;
        }
        let (_, event) = s.tick(HostTime(now));
        if event.is_some() {
            break;
        }
        assert!(now < 400.0, "the stage never ended");
    }
    assert!(s.player.finished() && !s.player.failed());
    assert!(!s.player.steps().is_empty(), "Adaptive: the play stepped");
    let mines = s.player.hazards().unwrap().mines();
    assert_eq!(
        mines.last().unwrap().state,
        ddi_engine::battle::HazardState::Pending,
        "the end does not wait for it"
    );
    let f = facts(&s);
    let shocks = f.shocks.unwrap();
    assert_eq!((shocks.hit, shocks.pending), (0, 1), "{shocks:?}");
    let earned = marks::earned(&f);
    assert!(
        !earned.contains(&BattleMark::EveryShockDodged),
        "{earned:?}"
    );
    assert!(earned.contains(&BattleMark::NeverInTrouble), "{earned:?}");
    assert_eq!(ends_said(&s), [NEVER]);
}

/// A stage's end with a shock in the play's last second, as
/// [`shock_in_the_margin`] played it.
struct Margin {
    s: PlaySession<FakeAudio, FakeInputs>,
    /// The marks' records.
    records: Vec<(String, String)>,
    /// Song seconds: the chart's last note's end; the shock's; the first
    /// frame its marks were read in and the first the play had finished
    /// in, judged.
    last: f64,
    shock: f64,
    read: f64,
    finished: f64,
}

impl Margin {
    /// The end line said, and the song second it was raised at.
    fn end_said(&self) -> (String, f64) {
        let ends: Vec<_> = self
            .s
            .announcer_trace()
            .entries()
            .filter_map(|e| Some((e.line.clone()?, e.at)))
            .filter(|(f, _)| {
                f == CLEARED || f.starts_with("battle mark") || f.starts_with("gameplay lamp")
            })
            .collect();
        assert_eq!(ends.len(), 1, "one end line: {ends:?}");
        let (line, at) = ends[0].clone();
        (line, self.s.song_second_at(at))
    }
}

const BREAK_FLAG: &str = "gameplay lamp break flag";

/// The window a stage's shocks are judged in, seconds each side.
fn shock_window() -> f64 {
    ddi_engine::battle::INJECTED_MINE_V0.window(&ddi_engine::rules::presets::ddi().judge)
}

/// An Adaptive stage on Beatucada's Medium single, autoplayed, with one
/// shock put `after` seconds past the last note of the chart the play
/// ends on: every note is judged while the play has not finished and
/// still judges its shocks ([`ddi_engine::player::END_MARGIN`]). Where
/// `step_on`, its lane's key is pressed that long before (or after) it.
fn shock_in_the_margin(after: f64, step_on: Option<f64>) -> Margin {
    let song = bundled("beatucada");
    let order = adaptive(&song, 3, 8, single_medium(&song));
    let cap = ddi_log::testing::capture("ddi::announcer=debug");
    let (mut s, clock) = stage_session(&song, &order, true, &[]);
    let folders: Vec<&str> = [CLEARED, BREAK_FLAG].into_iter().chain(MARKS).collect();
    s.set_voice(voice_of(&folders));
    let mut shock = None;
    let (mut read, mut finished) = (None, None);
    loop {
        *clock.borrow_mut() += 1.0 / 60.0;
        let now = *clock.borrow();
        let heard = s.player.clock().heard_now(HostTime(now));
        let last = s.player.judge().last_end_seconds().unwrap();
        if shock.is_none() && heard > last - 2.0 {
            let tick = s
                .player
                .judge()
                .notes()
                .iter()
                .filter(|n| n.judgeable)
                .map(|n| n.note.tick)
                .max()
                .unwrap();
            let mut at = tick;
            while s.player.timing().seconds_at(at) < last + after {
                at = ddi_chart::Tick(at.0 + 1);
            }
            let seconds = s.player.timing().seconds_at(at);
            assert!(seconds < last + after + 0.02, "{seconds} {last}");
            s.player
                .add_hazards(&[ddi_engine::battle::Hazard { tick: at, lane: 0 }])
                .expect("put in");
            if let Some(ahead) = step_on {
                let key = host_of(&s, seconds - ahead);
                s.inputs.key(key, "ArrowLeft", true);
                s.inputs.key(key + 0.03, "ArrowLeft", false);
            }
            shock = Some(seconds);
        }
        let (_, event) = s.tick(HostTime(now));
        let judged = s.player.judge_time(HostTime(now));
        if read.is_none() && read_marks(&s).is_some() {
            read = Some(judged);
        }
        if finished.is_none() && s.player.finished() {
            finished = Some(judged);
        }
        if event.is_some() {
            break;
        }
        assert!(now < 400.0, "the stage never ended");
    }
    assert!(s.player.finished() && !s.player.failed());
    let records = records(&cap);
    drop(cap);
    Margin {
        last: s.player.judge().last_end_seconds().unwrap(),
        s,
        records,
        shock: shock.unwrap(),
        read: read.expect("the marks read"),
        finished: finished.unwrap(),
    }
}

/// The stage's end waits for a shock still to come (the maintainer, after
/// review 9: "wait for the shock before speaking"). One due inside the
/// play's last second: nothing is said while it may land. Dodged, the end
/// is told as its window is over, with the marks the play ends with
/// (every shock dodged now, never in trouble); stepped on, as it is, with
/// the lamp it left (a Break Flag, not the Absolute Dito of a moment
/// before). The line, the marks kept and the results agree.
#[test]
fn a_stage_s_end_waits_for_a_shock_still_to_come() {
    use ddi_engine::battle::HazardState;
    use ddi_engine::rules::ddi::Lamp;
    let both = [BattleMark::EveryShockDodged, BattleMark::NeverInTrouble];
    let frame = 1.0 / 60.0 + 1e-6;
    let lag = ddi_engine::player::JUDGE_LAG;
    for (step_on, state, at_finish, said, kept) in [
        (
            None,
            HazardState::Avoided,
            Lamp::AbsoluteDito,
            DODGED,
            &both[..],
        ),
        (
            Some(0.03),
            HazardState::Hit,
            Lamp::BreakFlag,
            BREAK_FLAG,
            &[BattleMark::NeverInTrouble][..],
        ),
    ] {
        let mut m = shock_in_the_margin(0.4, step_on);
        let mines = m.s.player.hazards().unwrap().mines();
        assert_eq!(mines.last().unwrap().state, state);
        assert_eq!(lamp(&m.s), Some(at_finish), "{state:?}");
        let (line, at) = m.end_said();
        assert_eq!(line, said, "{state:?}");
        // As soon as it is judged, never before.
        let settled = match step_on {
            None => m.shock + shock_window() + lag,
            Some(ahead) => m.shock - ahead,
        };
        assert!(
            at >= settled - 1e-6 && at <= settled + 2.0 * frame,
            "{state:?}: said at {at}, settled at {settled} (last {})",
            m.last
        );
        assert!(at < m.finished, "{state:?}: before the play finishes");
        assert!((m.read - at).abs() <= frame, "{state:?}: one moment");
        assert_eq!(
            m.records.len(),
            usize::from(at_finish == Lamp::AbsoluteDito),
            "{state:?}: {:?}",
            m.records
        );
        let o = m.s.take_stage_outcome().unwrap();
        assert_eq!(o.marks, kept, "{state:?}");
    }
}

/// A shock whose second is past the play's end but whose window opens
/// before it may still be stepped on (review 9, F18: it counted as never
/// landing): the end waits for it, at the latest until the play finishes.
/// Not stepped on it is neither dodged nor hit: never in trouble alone.
/// Stepped on just before the end, the lamp and the life are the hit's.
#[test]
fn a_shock_inside_its_window_at_the_play_s_end_is_waited_for() {
    use ddi_engine::battle::HazardState;
    use ddi_engine::rules::ddi::Lamp;
    let ahead = shock_window() / 2.0 + 0.02;
    let after = ddi_engine::player::END_MARGIN + shock_window() / 2.0 - 0.02;
    let m = shock_in_the_margin(after, None);
    assert!(m.shock > m.last + ddi_engine::player::END_MARGIN);
    assert_eq!(
        m.s.player.hazards().unwrap().mines().last().unwrap().state,
        HazardState::Pending
    );
    let (line, at) = m.end_said();
    assert_eq!(line, NEVER);
    assert_eq!(m.read, m.finished, "as it finishes");
    assert!((at - m.finished).abs() <= 1.0 / 60.0 + 1e-6, "{at}");
    let m = shock_in_the_margin(after, Some(ahead));
    assert_eq!(
        m.s.player.hazards().unwrap().mines().last().unwrap().state,
        HazardState::Hit
    );
    assert_eq!(lamp(&m.s), Some(Lamp::BreakFlag));
    assert_eq!(m.end_said().0, BREAK_FLAG);
}

/// One whose window opens only after the play's end never lands: the end
/// is told at the last note, as with no shock at all.
#[test]
fn a_shock_past_the_play_s_end_is_not_waited_for() {
    let after = ddi_engine::player::END_MARGIN + shock_window() + 0.05;
    let m = shock_in_the_margin(after, None);
    let (line, at) = m.end_said();
    assert_eq!(line, NEVER, "every shock dodged is not known");
    assert!(
        at > m.last && at < m.last + 0.2 && at < m.finished - 0.5,
        "{at} {} {}",
        m.last,
        m.finished
    );
}

/// Beatucada's Medium single.
fn single_medium(song: &Song) -> usize {
    song.charts
        .iter()
        .position(|c| {
            c.layout == "dance-single"
                && c.difficulty == ddi_chart::Difficulty::Medium
                && c.derivation.is_none()
        })
        .unwrap()
}

/// Open point 2 (plan 2.23): a winner who played on after their gauge
/// emptied ends on a plain Clear. Seven one-star CPUs go out early on
/// Hard; the player, the decided winner, stops pressing: their fail is
/// Off (`FailPolicy::Off`), the gauge empties (its first emptying
/// kept), the play is not failed, and its lamp is Clear (DDI's
/// `Lamp::of`, the misses' breaks). The marks may then be said; never
/// in trouble is not given (the gauge emptied).
#[test]
fn a_winner_played_on_after_the_gauge_emptied_ends_on_a_plain_clear() {
    let song = bundled("beatucada");
    let mut practice = attacks_room(7, 0);
    let mut now = 0;
    let order = begin_at(&song, &mut practice, &mut now, HARD);
    let (mut s, clock) = stage_session(&song, &order, true, &[]);
    s.set_voice(voice_without(&[]));
    loop {
        *clock.borrow_mut() += 1.0 / 60.0;
        let now = *clock.borrow();
        if s.battle().is_some_and(|b| b.won()) {
            s.auto = None;
        }
        let (_, event) = s.tick(HostTime(now));
        if event.is_some() {
            break;
        }
        assert!(now < 400.0, "the stage never ended");
    }
    assert!(s.battle().unwrap().won());
    assert_eq!(s.player.ruleset().fail, ddi_engine::FailPolicy::Off);
    assert!(s.player.gauge_failed_at().is_some(), "the gauge emptied");
    assert!(!s.player.failed());
    assert_eq!(lamp(&s), Some(ddi_engine::rules::ddi::Lamp::Clear));
    // The CPUs out before any attack: no mark earned, cleared said.
    let f = facts(&s);
    assert_eq!(f.lowest_life, 0.0);
    assert_eq!(marks::earned(&f), []);
    assert_eq!(ends_said(&s), [CLEARED]);
}

const STANDING: &str = "battle last one standing";

/// A practice stage of `cpus` CPUs at `level`, attacks on, on Hard.
fn on_hard(song: &Song, cpus: u16, level: u8) -> StageOrder {
    let mut room = attacks_room(cpus, level);
    let mut now = 0;
    begin_at(song, &mut room, &mut now, HARD)
}

/// The steps of the director's trace entries asking for `line`, in order.
fn entries_of(
    s: &PlaySession<FakeAudio, FakeInputs>,
    line: &str,
) -> Vec<crate::announcer::trace::Entry> {
    s.announcer_trace()
        .entries()
        .filter(|e| e.kind == line)
        .cloned()
        .collect()
}

/// Whether trace entry `e` was dropped because a line had told the
/// stage's outcome for the player.
fn outcome_told(e: &crate::announcer::trace::Entry) -> bool {
    e.fate == crate::announcer::trace::Fate::Dropped
        && e.steps.iter().any(|st| {
            matches!(
                st,
                crate::announcer::trace::Step::Dropped {
                    reason: ddi_voice_director::Reason::OutcomeTold { .. },
                    ..
                }
            )
        })
}

/// A stage of two won by a knockout (review 8's follow-up, proposed; the
/// maintainer: "Knockout!" on a one against one): one CPU (seed 7, one
/// star, Hard), the player's attack active on it as it goes out, so the
/// stage is decided during the song with the player its winner alone.
/// The knockout mark's line is said then, in place of the last one
/// standing, and settles the stage as that does: at the end the mark is
/// asked for and dropped, as cleared would be, and nothing more is said.
/// A pack without the knockout's line says the last one standing there,
/// as before.
#[test]
fn a_knockout_in_a_stage_of_two_is_said_in_place_of_the_last_one_standing() {
    let song = bundled("beatucada");
    let order = on_hard(&song, 1, 1);
    let cap = ddi_log::testing::capture("ddi::announcer=debug");
    let folders: Vec<&str> = [STANDING, CLEARED].into_iter().chain(MARKS).collect();
    let s = voiced(&song, &order, 0.0, &[], voice_of(&folders));
    assert_eq!(lamp(&s), Some(ddi_engine::rules::ddi::Lamp::AbsoluteDito));
    let b = s.battle().unwrap();
    assert!(b.won());
    let f = facts(&s);
    let earned = marks::earned(&f);
    assert_eq!(earned[0], BattleMark::Knockout, "{f:?}");
    assert_eq!(said_by(&s), [KNOCKOUT]);
    // The stage's outcome: told by the knockout's line, the end's mark
    // asked for and dropped.
    let asked = entries_of(&s, KNOCKOUT);
    assert_eq!(asked.len(), 2, "{asked:?}");
    assert_eq!(asked[0].fate, crate::announcer::trace::Fate::Said);
    assert_eq!(asked[0].line.as_deref(), Some(KNOCKOUT));
    assert!(outcome_told(&asked[1]), "{:?}", asked[1]);
    assert_eq!(
        records(&cap),
        [(marks::names(&earned), "knockout".to_string())]
    );
    // What the stage's status line keeps: the last one standing, said
    // with the knockout's line.
    let told: Vec<_> = s
        .battle_told()
        .iter()
        .filter(|t| t.event == ddi_library::announcer::Battle::LastOneStanding)
        .map(|t| t.said)
        .collect();
    assert_eq!(
        told,
        [Some(ddi_library::announcer::Line::Mark(
            BattleMark::Knockout
        ))]
    );
    // Told in the very frame that decided the stage: only online waits.
    let lag = ddi_engine::player::JUDGE_LAG;
    let decided = host_of(&s, b.decided_at().unwrap() + lag);
    let at = s
        .battle_told()
        .iter()
        .find(|t| t.event == ddi_library::announcer::Battle::LastOneStanding)
        .map(|t| t.at);
    assert!(
        at.is_some_and(|at| (at - decided).abs() < 0.001),
        "{at:?} {decided}"
    );
    // A pack without the knockout's line: the last one standing, its
    // fallback, and still nothing at the end (the mark falls back on
    // cleared, dropped).
    let folders: Vec<&str> = [STANDING, CLEARED]
        .into_iter()
        .chain(MARKS)
        .filter(|f| *f != KNOCKOUT)
        .collect();
    let s = voiced(&song, &order, 0.0, &[], voice_of(&folders));
    assert_eq!(said_by(&s), [STANDING]);
    let asked = entries_of(&s, KNOCKOUT);
    assert_eq!(asked.len(), 2, "{asked:?}");
    assert_eq!(asked[0].line.as_deref(), Some(STANDING));
    assert!(outcome_told(&asked[1]), "{:?}", asked[1]);
    drop(cap);
}

/// A checkpoint runs `JUDGE_LAG` behind the song, a CPU's own presses are
/// judged at once: the CPU here goes out some milliseconds after a
/// checkpoint that has still to run as the stage is decided, and that
/// commits the player's first attack against it. A knockout, said and
/// kept: the win's line waits for the checkpoint, never longer than the
/// lag and a frame.
#[test]
fn a_checkpoint_still_to_run_as_the_cpu_goes_out_counts_for_the_knockout() {
    let song = bundled("some-things-must");
    let mut room = attacks_room_seeded(1, 1, 36);
    let order = begin_at(&song, &mut room, &mut 0, HARD);
    let folders: Vec<&str> = [STANDING, CLEARED].into_iter().chain(MARKS).collect();
    let mut s = voiced(&song, &order, -0.012, &[], voice_of(&folders));
    let b = s.battle().unwrap();
    // The stage was decided before the checkpoint could run, and its
    // attack is the only one the CPU was sent.
    let out = b.opponent_player(0).unwrap().gauge_failed_at().unwrap();
    let decided = b.decided_at().unwrap();
    let f = facts(&s);
    let [sent] = &f.sent[..] else {
        panic!("{f:?}");
    };
    let committed = sent.committed_us as f64 / 1e6;
    assert!(
        decided < committed && committed <= out,
        "{decided} {committed} {out}"
    );
    assert!(marks::knockout(&f.sent));
    assert_eq!(said_by(&s), [KNOCKOUT]);
    let told = s
        .battle_told()
        .iter()
        .find(|t| t.event == ddi_library::announcer::Battle::LastOneStanding)
        .map(|t| t.at)
        .unwrap();
    let lag = ddi_engine::player::JUDGE_LAG;
    let waited = told - host_of(&s, decided + lag);
    assert!((0.0..lag + 1.0 / 60.0).contains(&waited), "{waited}");
    let marks = s.take_stage_outcome().unwrap().marks;
    assert_eq!(marks.first(), Some(&BattleMark::Knockout), "{marks:?}");
}

/// The same wait, and the winner's own gauge empties during it (nearly
/// out, their last press comes too late for its note): having won, they
/// are still in, so the checkpoint runs in the next frame and the win's
/// line is said then, not a second later.
#[test]
fn a_winner_s_gauge_emptying_while_a_checkpoint_is_due_holds_no_line() {
    /// The checkpoint, the only note the last press can be for, and that
    /// press, past the note's last moment.
    const CHECKPOINT: f64 = 10.5;
    const LAST_NOTE: f64 = CHECKPOINT - 0.093_75;
    const LAST_PRESS: f64 = CHECKPOINT + 0.024;
    /// The autoplayer's presses kept from the start: the misses after
    /// them leave life for one miss less than there are.
    const PRESSES: usize = 20;
    let song = bundled("some-things-must");
    let challenge = song
        .charts
        .iter()
        .position(|c| {
            c.layout == "dance-single" && c.difficulty == ddi_chart::Difficulty::Challenge
        })
        .unwrap();
    let mut room = attacks_room_seeded(1, 1, 50);
    let order = begin_at(&song, &mut room, &mut 0, challenge);
    let (mut s, clock) = stage_session(&song, &order, true, &[]);
    let presses = &mut s.auto.as_mut().unwrap().events;
    let last = *presses
        .iter()
        .find(|p| (p.press - LAST_NOTE).abs() < 0.001)
        .unwrap();
    presses.truncate(PRESSES);
    presses.push(ddi_engine::autoplay::Press {
        press: LAST_PRESS,
        release: LAST_PRESS + 0.05,
        ..last
    });
    let line_told = |s: &PlaySession<FakeAudio, FakeInputs>| {
        let line = ddi_library::announcer::Battle::LastOneStanding;
        s.battle_told().iter().any(|t| t.event == line)
    };
    let won = loop {
        *clock.borrow_mut() += 1.0 / 60.0;
        let now = *clock.borrow();
        assert!(s.tick(HostTime(now)).1.is_none(), "the stage ended");
        if s.battle().unwrap().won() {
            break now;
        }
    };
    // Won with the checkpoint still to run, the gauge not empty yet.
    let b = s.battle().unwrap();
    let out = b.opponent_player(0).unwrap().gauge_failed_at().unwrap();
    assert!((CHECKPOINT..CHECKPOINT + 0.03).contains(&out), "{out}");
    assert!(b.checkpoint_due_by(out) && !line_told(&s));
    assert_eq!(s.player.gauge_failed_at(), None);
    *clock.borrow_mut() += 1.0 / 60.0;
    s.tick(HostTime(won + 1.0 / 60.0));
    // Emptied in the very next frame, which says the line.
    assert!(s.player.gauge_failed_at().is_some() && !s.player.failed());
    assert!(!s.battle().unwrap().checkpoint_due_by(out) && line_told(&s));
}

/// A stage of three or more: the last one standing is said, though the
/// player's attack knocked the last one out, and the mark is dropped at
/// the end (review 8): seven one-star CPUs on Hard, as the first test's.
#[test]
fn a_stage_of_more_than_two_says_the_last_one_standing_and_drops_the_mark() {
    let song = bundled("beatucada");
    let order = on_hard(&song, 7, 1);
    let folders: Vec<&str> = [STANDING, CLEARED].into_iter().chain(MARKS).collect();
    let s = voiced(&song, &order, 0.0, &[], voice_of(&folders));
    let b = s.battle().unwrap();
    assert!(b.won());
    assert_eq!(marks::earned(&facts(&s))[0], BattleMark::Knockout);
    assert_eq!(said_by(&s), [STANDING]);
    let asked = entries_of(&s, KNOCKOUT);
    assert_eq!(asked.len(), 1, "the end's mark alone: {asked:?}");
    assert!(outcome_told(&asked[0]), "{:?}", asked[0]);
}

/// A stage of two whose other went out with no attack of the player's
/// active on them (one CPU of the lowest level, out before any attack):
/// the last one standing, as before, and no mark at the end.
#[test]
fn a_stage_of_two_won_with_no_attack_active_says_the_last_one_standing() {
    let song = bundled("beatucada");
    let order = on_hard(&song, 1, 0);
    let folders: Vec<&str> = [STANDING, CLEARED].into_iter().chain(MARKS).collect();
    let s = voiced(&song, &order, 0.0, &[], voice_of(&folders));
    let b = s.battle().unwrap();
    assert!(b.won());
    assert!(!marks::knockout(&facts(&s).sent), "{:?}", facts(&s));
    assert_eq!(said_by(&s), [STANDING]);
    assert!(entries_of(&s, KNOCKOUT).iter().all(outcome_told));
}

/// Once the stage is won, by the last one standing's line (seven CPUs) or
/// the knockout's in a stage of two, a lamp above a plain Clear is still
/// told at the end of the player's own play (autoplayed a little late: a
/// full combo), after the winning line; the tests above have the rest (a
/// mark and Absolute Dito's cleared are not). A pack that lacks the lamp's
/// lines, whose last fallback is cleared, says nothing there.
#[test]
fn a_lamp_above_clear_is_told_after_a_win_and_never_as_cleared() {
    let song = bundled("beatucada");
    let lamps = [
        "gameplay lamp full combo",
        "gameplay lamp great flag",
        "gameplay lamp glorious full combo",
        "gameplay lamp glorious flag",
        "gameplay lamp amazing full combo",
    ];
    let folders: Vec<&str> = [STANDING, CLEARED].into_iter().chain(MARKS).collect();
    let all: Vec<&str> = folders.iter().copied().chain(lamps).collect();
    // (In the stage of two an attack is on the other as they go out only
    // for a player this little late.)
    for (cpus, late, won) in [(7, 0.03, STANDING), (1, 0.012, KNOCKOUT)] {
        let order = on_hard(&song, cpus, 1);
        let s = voiced(&song, &order, late, &[], voice_of(&all));
        assert!(s.battle().unwrap().won());
        let l = lamp(&s).unwrap();
        assert!(l >= ddi_engine::rules::ddi::Lamp::FullCombo, "{l:?}");
        let line = crate::announcer::moments::lamp_line(l).expect("not the top lamp");
        assert_eq!(said_by(&s), [won.to_string(), line.folder()], "{l:?}");
        // Without the lamps' lines: cleared's place, dropped.
        let s = voiced(&song, &order, late, &[], voice_of(&folders));
        assert_eq!(said_by(&s), [won], "{l:?}");
        let asked = entries_of(&s, &line.folder());
        assert_eq!(asked.len(), 1, "{asked:?}");
        assert!(outcome_told(&asked[0]), "{:?}", asked[0]);
    }
}

// ---- Round A1: the marks reach the stage's results ----

/// Every mark the play earned, as its end moment read them, goes with the
/// stage's outcome to the room's client for the stage's results, whatever
/// the announcer said (the highest alone, in cleared's place), whether it
/// spoke at all, and where a lamp above Clear was told instead; the
/// client's table of the stage has them, the same, and the room is told
/// nothing of them. The marks are those of the end moment, which waits for
/// a shock still to come, as the announcer's record says.
#[test]
fn every_mark_earned_goes_to_the_stage_s_results_whatever_was_said() {
    let song = bundled("beatucada");
    let mut practice = attacks_room(3, 8);
    let mut now = 0;
    let order = begin_at(&song, &mut practice, &mut now, LONG);
    let both = [BattleMark::EveryShockDodged, BattleMark::NeverInTrouble];
    let mut s = voiced(&song, &order, 0.0, &[], voice_without(&[]));
    assert_eq!(ends_said(&s), [DODGED], "the highest said");
    let o = s.take_stage_outcome().expect("its outcome");
    assert_eq!(o.marks, both, "every mark kept");
    // The announcer off: read and kept the same.
    let settings = Settings::default();
    let mut quiet = stage_played(&song, &settings, &order, true, &[], None, |_| {});
    assert!(said_by(&quiet).is_empty());
    assert_eq!(quiet.take_stage_outcome().unwrap().marks, both);
    // A lamp above Clear: its line said, no mark asked for; the marks
    // still kept for the screen.
    let mut late = voiced(&song, &order, 0.03, &[], voice_without(&[]));
    assert_eq!(ends_said(&late), [CLEARED]);
    let marks = late.take_stage_outcome().unwrap().marks;
    assert!(marks.contains(&BattleMark::EveryShockDodged), "{marks:?}");
    // Reported: the client keeps them for the stage's table; the report's
    // own run and details carry nothing new.
    let reported = crate::battle::report_outcome(&mut practice, o.clone());
    assert!(reported.taken.is_ok(), "{:?}", reported.taken);
    let table = practice.stage_table(order.stage).expect("its table");
    assert_eq!(table.marks, both);
    // A shock still to come past the last note, dodged: the marks as the
    // play ends with them.
    let mut m = shock_in_the_margin(0.4, None);
    assert_eq!(
        m.records,
        [(marks::names(&both), "every shock dodged".to_string())]
    );
    assert_eq!(m.s.take_stage_outcome().unwrap().marks, both);
}

/// A stage of two won by a knockout, its line said in place of the last
/// one standing during the play and nothing at the end: the stage's
/// results have the knockout, and every other mark earned, in order.
#[test]
fn a_stage_of_two_won_by_a_knockout_keeps_the_knockout_for_its_results() {
    let song = bundled("beatucada");
    let order = on_hard(&song, 1, 1);
    let folders: Vec<&str> = [STANDING, CLEARED].into_iter().chain(MARKS).collect();
    let mut s = voiced(&song, &order, 0.0, &[], voice_of(&folders));
    assert!(s.battle().unwrap().won());
    assert_eq!(said_by(&s), [KNOCKOUT]);
    let marks = s.take_stage_outcome().unwrap().marks;
    assert_eq!(marks.first(), Some(&BattleMark::Knockout), "{marks:?}");
    let mut sorted = marks.clone();
    sorted.sort();
    assert_eq!(sorted, marks, "in the marks' order");
    // The same battle asked with a play that failed (nothing pressed): the
    // knockout is a feat still, and no mark of a failed play's.
    let (mut failed, clock) = stage_session(&song, &order, false, &[]);
    assert!(run_until(&mut failed, &clock, 60.0, 400.0).is_some());
    assert!(failed.player.failed());
    let b = s.battle().unwrap();
    let feats = marks::earned(&b.mark_facts(&failed.player));
    assert!(feats.contains(&BattleMark::Knockout), "{feats:?}");
    assert_eq!(b.marks_now(&failed.player), []);
}

/// No marks for a play left before its end (a forfeit), one out of the
/// stage (its life ran out), or a stage only watched.
#[test]
fn a_play_left_out_or_watched_has_no_marks() {
    let song = bundled("beatucada");
    // Left during the play.
    let mut practice = attacks_room(3, 8);
    let mut now = 0;
    let order = begin_at(&song, &mut practice, &mut now, LONG);
    let (mut s, clock) = stage_session(&song, &order, true, &[]);
    assert!(run_until(&mut s, &clock, 60.0, 30.0).is_none());
    let o = s.leave_now(HostTime(30.0)).expect("its outcome");
    assert_eq!(o.mine, ddi_room::Run::Forfeit);
    assert_eq!(o.marks, []);
    // Nothing pressed: out, watching on to the end.
    let (mut s, clock) = stage_session(&song, &order, false, &[]);
    assert!(run_until(&mut s, &clock, 60.0, 400.0).is_some(), "it ends");
    assert!(s.player.failed());
    let o = s.take_stage_outcome().unwrap();
    assert!(
        !o.watched && matches!(o.mine, ddi_room::Run::Out { .. }),
        "{:?}",
        o.mine
    );
    assert_eq!(o.marks, []);
    assert_eq!(s.battle().unwrap().marks_now(&s.player), []);
    // Watched.
    let mut watching = attacks_room(3, 8);
    let mut now = 0;
    let order = super::begin_watching(&song, &mut watching, &mut now, LONG);
    let (mut s, clock) = stage_session(&song, &order, false, &[]);
    assert!(run_until(&mut s, &clock, 60.0, 400.0).is_some(), "it ends");
    let o = s.take_stage_outcome().unwrap();
    assert!(o.watched);
    assert_eq!(o.marks, []);
    assert_eq!(s.battle().unwrap().marks_now(&s.player), []);
}

/// Two stages of a match reported to their room, the first's marks kept,
/// the second with none (the player out of it): its table has none, the
/// first's still its own (review 9, F29).
#[test]
fn a_stage_reported_without_marks_has_none_of_the_stage_before() {
    let song = bundled("beatucada");
    let mut practice = attacks_room(3, 8);
    let rules = MatchRules {
        stages: 2,
        ..practice.rules().clone()
    };
    practice.save_rules(rules).unwrap();
    let mut now = 0;
    let mut tables = Vec::new();
    for auto in [true, false] {
        let order = begin_at(&song, &mut practice, &mut now, LONG);
        let (mut s, clock) = stage_session(&song, &order, auto, &[]);
        assert!(run_until(&mut s, &clock, 60.0, 400.0).is_some(), "it ends");
        assert_eq!(s.player.failed(), !auto);
        let o = s.take_stage_outcome().expect("its outcome");
        let marks = o.marks.clone();
        assert_eq!(marks.is_empty(), !auto, "{marks:?}");
        let reported = crate::battle::report_outcome(&mut practice, o);
        assert!(reported.taken.is_ok(), "{:?}", reported.taken);
        practice.results_shown();
        tables.push((order.stage, marks));
    }
    for (stage, marks) in tables {
        assert_eq!(practice.stage_table(stage).expect("its table").marks, marks);
    }
}

/// A play that fails inside its last second, after its marks were read at
/// its end moment (review 9): its outcome keeps none of them, as a play
/// that failed before it has none. Beatucada's Medium against three
/// eight-star CPUs, out at zero life: autoplayed but for its last notes
/// (the life low, every shock of the play dodged: that mark read at the
/// end moment), then a shock in each lane inside the second after the
/// last note, each stepped on: the life runs out before the play
/// finishes, and the player's row is one out of the stage, with no mark.
#[test]
fn a_play_failing_after_its_end_moment_keeps_no_marks() {
    const KEYS: [&str; 4] = ["ArrowLeft", "ArrowDown", "ArrowUp", "ArrowRight"];
    let song = bundled("beatucada");
    let mut practice = attacks_room(3, 8);
    let mut now = 0;
    let order = begin_at(&song, &mut practice, &mut now, LONG);
    let (mut s, clock) = stage_session(&song, &order, true, &[]);
    // Nothing pressed from a little before the ninth note from the end.
    let mut times: Vec<f64> = s
        .player
        .judge()
        .notes()
        .iter()
        .filter(|n| n.judgeable)
        .map(|n| n.seconds)
        .collect();
    times.sort_by(f64::total_cmp);
    let rest = times[times.len() - 9] - 0.2;
    let mut read: Option<Vec<BattleMark>> = None;
    loop {
        *clock.borrow_mut() += 1.0 / 60.0;
        let now = *clock.borrow();
        let heard = s.player.clock().heard_now(HostTime(now));
        if heard >= rest {
            s.auto = None;
        }
        let (_, event) = s.tick(HostTime(now));
        if read.is_none()
            && let Some(marks) = read_marks(&s)
        {
            // The end moment: the marks read, the play neither failed
            // nor finished, a second at most left of it.
            assert!(!s.player.failed() && !s.player.finished());
            let life = s.player.ruleset().gauge.life();
            assert!(life > 0.0 && life <= 0.2, "{life}");
            assert_eq!(marks, [BattleMark::EveryShockDodged]);
            let last = s.player.judge().last_end_seconds().unwrap();
            let mut tick = ddi_chart::Tick(0);
            for (lane, key) in KEYS.iter().enumerate() {
                let due = heard + 0.2 + 0.05 * lane as f64;
                while s.player.timing().seconds_at(tick) < due {
                    tick = ddi_chart::Tick(tick.0 + 1);
                }
                let seconds = s.player.timing().seconds_at(tick);
                assert!(seconds < last + 0.9, "{seconds} {last}");
                let shock = ddi_engine::battle::Hazard {
                    tick,
                    lane: lane as u8,
                };
                s.player.add_hazards(&[shock]).expect("put in");
                let at = host_of(&s, seconds);
                s.inputs.key(at, key, true);
                s.inputs.key(at + 0.03, key, false);
            }
            read = Some(marks);
        }
        if event.is_some() {
            break;
        }
        assert!(now < 400.0, "the stage never ended");
    }
    assert!(read.is_some(), "the end moment came");
    assert!(s.player.failed(), "the life ran out in the last second");
    let o = s.take_stage_outcome().expect("its outcome");
    assert!(
        !o.watched && matches!(o.mine, ddi_room::Run::Out { .. }),
        "{:?}",
        o.mine
    );
    assert_eq!(o.marks, [], "none kept by a play that failed");
}

/// A play left inside its last second, after its end moment read a mark:
/// its outcome is a forfeit's and keeps none, though the play neither
/// failed nor lost the mark. Left by the player (the stage goes on
/// between the CPUs and is watched to its end), or cut short by the
/// system.
#[test]
fn a_play_left_after_its_end_moment_keeps_no_marks() {
    let song = bundled("beatucada");
    let mut practice = attacks_room(3, 8);
    let mut now = 0;
    let order = begin_at(&song, &mut practice, &mut now, LONG);
    for interrupted in [false, true] {
        let (mut s, clock) = stage_session(&song, &order, true, &[]);
        let mut read: Option<Vec<BattleMark>> = None;
        let event = loop {
            *clock.borrow_mut() += 1.0 / 60.0;
            let now = *clock.borrow();
            let (_, event) = s.tick(HostTime(now));
            if let Some(event) = event {
                break event;
            }
            if read.is_none()
                && let Some(marks) = read_marks(&s)
            {
                assert!(!s.player.failed() && !s.player.finished());
                if interrupted {
                    s.inputs.interrupted = true;
                } else {
                    s.leave();
                }
                read = Some(marks);
            }
            assert!(now < 400.0, "the stage never ended");
        };
        let what = format!("interrupted: {interrupted}");
        assert_eq!(
            read.as_deref(),
            Some(&[BattleMark::EveryShockDodged, BattleMark::NeverInTrouble][..]),
            "{what}"
        );
        assert_eq!(
            matches!(event, SessionEvent::Interrupted),
            interrupted,
            "{what}"
        );
        assert!(interrupted || matches!(event, SessionEvent::Aborted { .. }));
        let o = s.take_stage_outcome().expect("its outcome");
        assert_eq!(o.mine, ddi_room::Run::Forfeit, "{what}");
        assert!(!o.watched, "{what}");
        assert_eq!(o.marks, [], "{what}");
    }
}
