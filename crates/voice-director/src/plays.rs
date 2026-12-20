//! Every type of play as states and branches: the phases a play goes
//! through, and from each the moments that can be raised there, on what
//! condition. Data for the study page's graph, laid out from here (with
//! [`crate::Rules`]' classes, table and places) and never drawn by hand.
//!
//! The director does not read these: it is told moments. They say where
//! moments come from today (`ddi_session::announcer`, the map in part 1
//! of plan `announcer-revamp`) and where the draft's would
//! (marked `proposed`: their makers are not built; the study scripts them).

use crate::Place;
use serde::{Deserialize, Serialize};

/// One type of play.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlayType {
    pub place: Place,
    pub title: String,
    pub about: String,
    pub phases: Vec<Phase>,
    pub edges: Vec<Edge>,
    pub branches: Vec<Branch>,
}

/// A state of the play.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Phase {
    pub id: String,
    pub title: String,
    /// Phases of one region are one at a time; two regions run side by
    /// side (the play's course and the hidden evaluation).
    pub region: String,
    /// The draft's, not built.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub proposed: bool,
}

/// How the play goes from one phase to another.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Edge {
    pub from: String,
    pub to: String,
    pub when: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub proposed: bool,
}

/// A moment that can be raised in some phases.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Branch {
    pub phases: Vec<String>,
    /// A [`crate::Kind`]'s id.
    pub kind: String,
    pub when: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub proposed: bool,
}

fn phase(id: &str, title: &str, region: &str, proposed: bool) -> Phase {
    Phase {
        id: id.into(),
        title: title.into(),
        region: region.into(),
        proposed,
    }
}

fn edge(from: &str, to: &str, when: &str, proposed: bool) -> Edge {
    Edge {
        from: from.into(),
        to: to.into(),
        when: when.into(),
        proposed,
    }
}

fn branch(phases: &[&str], kind: &str, when: &str, proposed: bool) -> Branch {
    Branch {
        phases: phases.iter().map(|p| p.to_string()).collect(),
        kind: kind.into(),
        when: when.into(),
        proposed,
    }
}

const DANCING: &[&str] = &["playing", "danger", "last_life"];

/// A play's course: the phases every play of notes shares.
fn course(out: &str) -> (Vec<Phase>, Vec<Edge>) {
    let phases = vec![
        phase("before", "Before the first note", "play", false),
        phase("playing", "Playing", "play", false),
        phase("danger", "Life in danger", "play", false),
        phase("last_life", "Last life (a gauge of lives)", "play", false),
        phase("cleared", "Ended: cleared", "play", false),
        phase("failed", out, "play", false),
        phase("quit", "Ended: quit or restarted", "play", false),
    ];
    let edges = vec![
        edge("before", "playing", "the first note's time", false),
        edge("playing", "danger", "life falls into danger", false),
        edge("danger", "playing", "life climbs out of danger", false),
        edge(
            "playing",
            "last_life",
            "a gauge of lives comes to one",
            false,
        ),
        edge(
            "danger",
            "last_life",
            "a gauge of lives comes to one",
            false,
        ),
        edge("playing", "cleared", "the song ends, life left", false),
        edge("danger", "cleared", "the song ends, life left", false),
        edge("last_life", "cleared", "the song ends, life left", false),
        edge("danger", "failed", "life runs out (fail on)", false),
        edge("last_life", "failed", "the last life is lost", false),
        edge(
            "playing",
            "quit",
            "Escape held or twice, the quit button",
            false,
        ),
        edge(
            "danger",
            "quit",
            "Escape held or twice, the quit button",
            false,
        ),
        edge(
            "last_life",
            "quit",
            "Escape held or twice, the quit button",
            false,
        ),
        edge("quit", "before", "R held or twice: a restart", false),
    ];
    (phases, edges)
}

/// The hidden evaluation's states (C5): proposed.
fn evaluation() -> (Vec<Phase>, Vec<Edge>) {
    let states = [
        ("rough", "Evaluation: rough"),
        ("even", "Evaluation: even"),
        ("strong", "Evaluation: strong"),
        ("on_fire", "Evaluation: on fire"),
    ];
    let phases = states
        .iter()
        .map(|(id, t)| phase(&format!("eval_{id}"), t, "evaluation", true))
        .collect();
    let mut edges = Vec::new();
    for w in states.windows(2) {
        let (a, b) = (w[0].0, w[1].0);
        edges.push(edge(
            &format!("eval_{a}"),
            &format!("eval_{b}"),
            "the play pulls ahead of the player's usual",
            true,
        ));
        edges.push(edge(
            &format!("eval_{b}"),
            &format!("eval_{a}"),
            "the play falls behind the player's usual",
            true,
        ));
    }
    (phases, edges)
}

/// A play's own lines, today's and the draft's.
fn play_branches(evaluated: bool) -> Vec<Branch> {
    let mut b = vec![
        branch(
            &["before"],
            "ready",
            "the play opens: at now + lead, if it fits before the first note",
            false,
        ),
        branch(
            &["before"],
            "here_we_go",
            "placed to end just before the first note",
            false,
        ),
        branch(
            &["before"],
            "restart",
            "a restart's opening, in ready's place",
            false,
        ),
        branch(
            DANCING,
            "milestone",
            "a hit takes the combo past a hundred the pack has a line for",
            false,
        ),
        branch(
            DANCING,
            "combo_broken",
            "a miss or a hold let go breaks a combo of 50 or more",
            false,
        ),
        branch(
            DANCING,
            "mistake",
            "any miss: the mistake's marker, which may draw the retort",
            true,
        ),
        branch(
            &["playing", "danger"],
            "life_lost",
            "a gauge of lives drops, more than one left",
            false,
        ),
        branch(
            &["playing", "danger"],
            "last_life",
            "a gauge of lives drops to one",
            false,
        ),
        branch(
            &["playing"],
            "comment_hot",
            "10 s since the last remark, life full (today; the evaluation takes its place)",
            false,
        ),
        branch(
            &["playing"],
            "comment_good",
            "10 s since the last remark, life not full (today; the evaluation takes its place)",
            false,
        ),
        branch(
            &["danger"],
            "danger",
            "10 s since the last remark, in danger",
            false,
        ),
        branch(
            DANCING,
            "oni",
            "10 s since the last remark, on a gauge of lives",
            false,
        ),
        branch(
            DANCING,
            "spot_clean",
            "a trouble spot of this chart ends without a miss",
            true,
        ),
        branch(
            DANCING,
            "spot_clean_first",
            "a trouble spot ends clean for the first time",
            true,
        ),
        branch(
            DANCING,
            "spot_ahead",
            "a trouble spot of this chart comes up: said only where its voice ends before the spot (O7, decided: supported, silent where a pack has no line)",
            true,
        ),
        branch(
            &["playing"],
            "comeback",
            "after a near fail (4 s below the danger line within 15 s), life held above 50% for 8 s, notes coming (O12, decided)",
            true,
        ),
        branch(
            DANCING,
            "retort",
            "raised by the director: a mistake inside praise being said",
            true,
        ),
        branch(
            &["cleared"],
            "cleared",
            "the play ends with life left (under DDI, decided: a plain Clear, Absolute Dito, or a lamp line the pack lacks)",
            false,
        ),
        branch(
            &["cleared"],
            "full_combo",
            "the play ends without a combo break (under DDI, decided 2026-12-15: the lamp's line in its place)",
            false,
        ),
        branch(
            &["cleared"],
            "end_lamp",
            "under DDI, the play's lamp above Clear, Absolute Dito apart: its line alone, cleared its last fallback (decided 2026-12-15 and 2026-12-16)",
            true,
        ),
        branch(&["failed"], "failed", "life runs out", false),
        branch(
            &["quit"],
            "stop",
            "a quit or a restart ends the line speaking",
            false,
        ),
    ];
    if evaluated {
        for s in ["rough", "even", "strong", "on_fire"] {
            b.push(branch(
                &[&format!("eval_{s}")],
                &format!("remark_{s}"),
                "the evaluation comes to this state (10 s since the last remark)",
                true,
            ));
        }
    }
    b
}

fn battle_branches() -> Vec<Branch> {
    vec![
        branch(
            &["before"],
            "match_begin",
            "the match's first stage starts",
            false,
        ),
        branch(&["before"], "stage_begin", "a stage starts", false),
        branch(
            &["before"],
            "final_stage",
            "the match's last stage starts",
            false,
        ),
        branch(
            DANCING,
            "attack_incoming",
            "an attack against the player is committed; until its first shock comes into view",
            false,
        ),
        branch(
            DANCING,
            "attack_launched",
            "the player's own attack is launched",
            false,
        ),
        branch(
            DANCING,
            "life_critical",
            "life falls to the critical level",
            false,
        ),
        branch(
            DANCING,
            "step_up",
            "Adaptive charts: a step up, until its boundary",
            false,
        ),
        branch(
            DANCING,
            "step_down",
            "Adaptive charts: a step down, until its boundary",
            false,
        ),
        branch(
            DANCING,
            "survivors",
            "the competitors still in fall to a count with a line",
            false,
        ),
        branch(
            &["out"],
            "eliminated",
            "the player's life runs out in the stage",
            false,
        ),
        branch(
            &["cleared", "out"],
            "song_finished",
            "the song ends with the stage undecided",
            false,
        ),
        branch(
            &["decided"],
            "stage_won",
            "the stage is decided: the player won (decided 2026-12-16: at the results the place's fallback, during the play last one standing's)",
            false,
        ),
        branch(
            DANCING,
            "last_one_standing",
            "everyone else is out before the song ends, in place of stage won (decided 2026-12-16)",
            true,
        ),
        branch(
            DANCING,
            "knockout_standing",
            "in a stage of two, the other goes out to the player's attack before the song ends: the knockout mark's line in place of last one standing (proposed after review 8)",
            true,
        ),
        branch(
            &["decided"],
            "stage_not_won",
            "the stage is decided: another won",
            false,
        ),
        branch(
            &["decided"],
            "stage_drawn",
            "the stage is decided: a draw",
            false,
        ),
        branch(
            &["decided"],
            "match_won",
            "the match's last stage is decided: the player won it",
            false,
        ),
        branch(
            &["decided"],
            "match_not_won",
            "the match's last stage is decided: another won it",
            false,
        ),
        branch(
            &["decided"],
            "match_drawn",
            "the match's last stage is decided: a draw",
            false,
        ),
    ]
}

/// A battle stage's own end and results (decided 2026-12-16).
fn stage_end_branches() -> Vec<Branch> {
    vec![
        branch(
            &["cleared"],
            "end_mark",
            "under DDI, a plain Clear or Absolute Dito with a mark: the highest mark's line in place of cleared",
            true,
        ),
        branch(
            &["grade_landed"],
            "stage_grade",
            "the stage's grade lands: the grade's line, as on a play's results",
            true,
        ),
        branch(
            &["points"],
            "stage_first",
            "the player alone first in the stage",
            true,
        ),
        branch(
            &["points"],
            "stage_first_shared",
            "the player first with others: said as first",
            true,
        ),
        branch(&["points"], "stage_second", "second in the stage", true),
        branch(&["points"], "stage_third", "third in the stage", true),
        branch(
            &["points"],
            "stage_placed",
            "fourth or lower in the stage",
            true,
        ),
        branch(
            &["rows"],
            "standings_lead",
            "not on the match's first or final stage: the player takes first place in the match",
            true,
        ),
        branch(
            &["rows"],
            "standings_up",
            "not on the first or final stage: up in the match, not to first",
            true,
        ),
        branch(
            &["rows"],
            "standings_down",
            "not on the first or final stage: down in the match",
            true,
        ),
        branch(
            &["rows"],
            "match_first",
            "the final stage: the match won alone",
            true,
        ),
        branch(
            &["rows"],
            "match_first_shared",
            "the final stage: the match's first place shared, said as first",
            true,
        ),
        branch(
            &["rows"],
            "match_second",
            "the final stage: second in the match",
            true,
        ),
        branch(
            &["rows"],
            "match_third",
            "the final stage: third in the match",
            true,
        ),
        branch(
            &["rows"],
            "match_placed",
            "the final stage: fourth or lower in the match",
            true,
        ),
    ]
}

/// A battle stage's results, beside its course (decided 2026-12-16).
fn stage_results() -> (Vec<Phase>, Vec<Edge>) {
    let phases = vec![
        phase(
            "grade_landed",
            "The stage's grade landed",
            "stage results",
            true,
        ),
        phase(
            "points",
            "The stage's points come in",
            "stage results",
            true,
        ),
        phase(
            "rows",
            "The rows slide to the match's order",
            "stage results",
            true,
        ),
    ];
    let edges = vec![
        edge(
            "grade_landed",
            "points",
            "0.3 s after the grade landed and the room confirmed the stage, the later",
            true,
        ),
        edge(
            "points",
            "rows",
            "1.05 s later (at once where a press skipped or under reduced motion)",
            true,
        ),
    ];
    (phases, edges)
}

fn stage_course() -> (Vec<Phase>, Vec<Edge>) {
    let (mut phases, mut edges) = course("Ended: failed (Play on)");
    phases.push(phase("out", "Out of the stage", "play", false));
    phases.push(phase("decided", "The stage decided", "play", false));
    edges.extend([
        edge("danger", "out", "life runs out (Out)", false),
        edge("last_life", "out", "life runs out (Out)", false),
        edge("cleared", "decided", "everyone's play is judged", false),
        edge("out", "decided", "the others' plays decide it", false),
        edge("failed", "decided", "everyone's play is judged", false),
    ]);
    (phases, edges)
}

fn results_type(place: Place, title: &str, about: &str) -> PlayType {
    PlayType {
        place,
        title: title.into(),
        about: about.into(),
        phases: vec![
            phase("reveal", "The grade being revealed", "results", false),
            phase("landed", "The grade landed", "results", false),
        ],
        edges: vec![edge(
            "reveal",
            "landed",
            "the grade lands (or a press skips it)",
            false,
        )],
        branches: vec![
            branch(
                &["landed"],
                "first_clear",
                "the chart's first clear (reads earlier plays)",
                false,
            ),
            branch(
                &["landed"],
                "new_record",
                "a best beaten (reads earlier plays)",
                false,
            ),
            branch(
                &["landed"],
                "full_combo_result",
                "a full combo, by its best judgment",
                false,
            ),
            branch(&["landed"], "grade", "the grade's own line", false),
            branch(&["landed"], "cheer", "after the grade: a cheer", false),
            branch(&["landed"], "quit", "the play was quit", false),
        ],
    }
}

/// Every type of play.
pub fn plays() -> Vec<PlayType> {
    let (mut phases, mut edges) = course("Ended: failed");
    let (ep, ee) = evaluation();
    phases.extend(ep);
    edges.extend(ee);
    let own = PlayType {
        place: Place::Play,
        title: "A play of one's own".into(),
        about: "Freeplay: every line of a play, and the draft's evaluation, trouble spots and retort (proposed).".into(),
        phases: phases.clone(),
        edges: edges.clone(),
        branches: play_branches(true),
    };
    let (mut sp, mut se) = stage_course();
    let (ep, ee) = evaluation();
    sp.extend(ep);
    se.extend(ee);
    let (rp, re) = stage_results();
    sp.extend(rp);
    se.extend(re);
    let mut stage_branches = play_branches(true);
    stage_branches.extend(battle_branches());
    stage_branches.extend(stage_end_branches());
    let stage = PlayType {
        place: Place::Stage,
        title: "A battle stage".into(),
        about: "A play with the battle's lines beside it; the evaluation's remarks only where O15 says so. Its results (decided 2026-12-16): the grade's line, the place in the stage, the change in the standings or on the final stage the place in the match.".into(),
        phases: sp.clone(),
        edges: se,
        branches: stage_branches,
    };
    let (cp, ce) = course("Ended: failed");
    let replay = PlayType {
        place: Place::Replay,
        title: "A replay".into(),
        about: "Speaks in play as the play did; reads no earlier plays (no first clear, no new record), no evaluation (O11).".into(),
        phases: cp.clone(),
        edges: ce.clone(),
        branches: play_branches(false),
    };
    let playtest = PlayType {
        place: Place::Playtest,
        title: "A playtest".into(),
        about: "The chart editor's playtest: as a replay, no earlier plays.".into(),
        phases: cp,
        edges: ce,
        branches: play_branches(false),
    };
    let (wp, we) = stage_course();
    let watched = PlayType {
        place: Place::Watched,
        title: "A watched stage".into(),
        about: "A spectator's, or a player out of a stage that goes on: the battle's lines only."
            .into(),
        phases: wp,
        edges: we,
        branches: battle_branches(),
    };
    let calibration = PlayType {
        place: Place::Calibration,
        title: "Calibration".into(),
        about: "Speaks nothing.".into(),
        phases: vec![phase("testing", "The test", "play", false)],
        edges: Vec::new(),
        branches: Vec::new(),
    };
    let select = PlayType {
        place: Place::Select,
        title: "Song select".into(),
        about: "Its intro on arriving, and a comment when a chart is started; the draft's comments read the player model (proposed).".into(),
        phases: vec![
            phase("arrived", "Arrived", "select", false),
            phase("browsing", "Browsing", "select", false),
            phase("started", "A chart started", "select", false),
        ],
        edges: vec![
            edge("arrived", "browsing", "the intro said or skipped", false),
            edge("browsing", "started", "Enter on a chart", false),
        ],
        branches: vec![
            branch(&["arrived"], "intro", "song select opens", false),
            branch(&["started"], "comment_new", "a chart never played", false),
            branch(&["started"], "comment_repeat", "the chart played last", false),
            branch(&["started"], "comment_hard", "a hard chart", false),
            branch(&["started"], "comment_general", "any other chart", false),
            branch(&["started"], "comment_chasing", "a chart whose best is close to the next letter", true),
            branch(&["started"], "comment_favorite", "a chart the player comes back to", true),
            branch(&["started"], "comment_stretch", "a chart beyond the player's usual", true),
            branch(&["started"], "comment_comfortable", "a chart well within the player's usual", true),
        ],
    };
    vec![
        own,
        stage,
        results_type(
            Place::Results,
            "The results",
            "A queue of lines once the grade landed; a replay's and a playtest's read no earlier plays.",
        ),
        select,
        replay,
        watched,
        calibration,
        playtest,
    ]
}
