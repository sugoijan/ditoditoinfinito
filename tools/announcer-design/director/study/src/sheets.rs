//! Each line's situation: one sheet a person can write its text from
//! (round AV3). What is about the game today was read from its code
//! (`crates/session/src/announcer.rs`, `crates/session/src/battle.rs`,
//! `crates/ui/src/screens/select.rs`, the library's `announcer.rs`) on
//! 2026-12-14; what the draft proposes is marked proposed. The rest of
//! each sheet (its class, what it cuts and what cuts it, how late the
//! director may say it, where, its fallback) is made here from the rules
//! and the lines' catalog, so a changed rule changes the sheet.
//!
//! The page's Lines tab, the revamp document's section on the new lines
//! and the comments above the new lines in `pack.toml` are all made from
//! this ([`sheets`], [`markdown`], [`pack_comment`]).

use crate::packs::LineInfo;
use ddi_voice_director::{Action, Class, Kind, Origin, Place, Rules, Sense, Shape, Tag};
use serde::Serialize;

/// What is written by hand for a sheet.
pub struct Situation {
    pub id: &'static str,
    pub title: &'static str,
    /// The director's kind of moment that says it.
    pub kind: &'static str,
    /// The lines it covers.
    pub lines: &'static [&'static str],
    /// Today's condition, exactly; none for a line the game does not say.
    pub when_today: Option<&'static str>,
    /// The draft's proposal; none where it keeps today's.
    pub when_proposed: Option<&'static str>,
    /// What the player just did or saw.
    pub saw: &'static str,
    /// What its text may not assume.
    pub not_assume: &'static [&'static str],
    /// How late today, after what it is about.
    pub late_today: Option<&'static str>,
    /// How often today.
    pub often_today: Option<&'static str>,
    /// What may be heard just before it, beyond what the rules give.
    pub before: Option<&'static str>,
    /// A scenario that shows it.
    pub show: &'static str,
    /// A line proposed for a moment today's game has (round AV5's grade
    /// by our own letters): the draft's, whatever its kind.
    pub proposed: bool,
    /// Its `when_proposed` is the maintainer's decision (2026-12-15, the
    /// results' lines under DDI), not built yet.
    pub decided: bool,
}

const BLANK: Situation = Situation {
    id: "",
    title: "",
    kind: "",
    lines: &[],
    when_today: None,
    when_proposed: None,
    saw: "",
    not_assume: &[],
    late_today: None,
    often_today: None,
    before: None,
    show: "",
    proposed: false,
    decided: false,
};

/// When the grade's own line is said: round AV5's proposal of our own
/// letters, in the results' order the maintainer decided on 2026-12-15
/// (section 2.21).
const GRADE_DECIDED: &str = "Under DDI, on the results as the grade lands, the first of the results' lines: the lamp's line, where the play earned one above Clear, was said alone at the play's end, and none is said on the results. Then first clear or new record, then near the next letter where it applies (decided 2026-12-16: no longer at most one of the three), then the cheer from SS up, as today; every line that applies is said (O19: no cap). After a press that skipped the reveal, it alone is said (O18: the first). Not on a fail's or a quit's results. In a battle stage too (decided 2026-12-16: new there), as the stage's grade lands, then the player's place in the stage and the change in the standings. A StepMania-family pack without it says the folder today's game says for that grade.";

/// When the lamp's own line is said: at the play's end, as the
/// maintainer decided on 2026-12-15 (section 2.21; round AV6 had proposed
/// it on the results).
const LAMP_DECIDED: &str = "Under DDI, at the play's end, in place of today's full combo line, and alone: cleared is not said after it (decided 2026-12-16), only in its place where the pack has no line for the lamp, as its last fallback. Said at the end moment (Song ending, decided 2026-12-16): after the last note by default, never before its own time; at a fade's end where the player set a fade (1 to 10 s); when the music ends where they chose that (Enter or Start skips there); a battle stage always after the last note. Only for a lamp above Clear: a plain Clear says cleared and a fail failed, as today, and Absolute Dito has no lamp line there (its end says cleared, decided 2026-12-16; its own line says it as the grade lands). In a battle stage too. It reads the play's own lamp, so a stray press counted as a Boo makes it the Break Flag's line where today's full combo rule, which counts no Boo, would say a full combo. Never on the results: a full combo is said once.";

/// A battle stage's place line (decided 2026-12-16).
const PLACE_DECIDED: &str = "At a battle stage's results (decided 2026-12-16), as the stage's points come in on the Standings: 0.3 s after the stage's grade has landed and the room has confirmed the stage, whichever is later, after the grade's line in the stage's queue. A shared place is said as that place. In place of today's stage won, not won or drawn there.";

/// The change in the standings (decided 2026-12-16).
const STANDINGS_DECIDED: &str = "At a battle stage's results (decided 2026-12-16), as the standings' rows begin to slide to the match's new order: 1.35 s after the stage's grade has landed and the room has confirmed the stage, whichever is later, after the place's line in the stage's queue. Nothing where the player's place in the match is unchanged, nothing on the match's first stage (no standings before it); on its final stage the place in the match is said instead.";

/// The place in the match (decided 2026-12-16).
const MATCH_PLACE_DECIDED: &str = "On the match's final stage, at its results (decided 2026-12-16), as the standings' rows begin to slide: 1.35 s after the stage's grade has landed and the room has confirmed the stage, whichever is later, after the place's line in the queue, in place of the change in the standings. A shared place is said as that place. In place of today's match won, not won or drawn.";

const BATTLE_LATE: &str = "At once where nothing speaks; after a combo or end line's voice (no window); over a battle line of lower priority (both play); dropped behind one of equal or higher priority.";

const HUNDREDS: &[&str] = &[
    "gameplay 100 combo",
    "gameplay 200 combo",
    "gameplay 300 combo",
    "gameplay 400 combo",
    "gameplay 500 combo",
    "gameplay 600 combo",
    "gameplay 700 combo",
    "gameplay 800 combo",
    "gameplay 900 combo",
    "gameplay 1000 combo",
];
const PAST_1000: &[&str] = &[
    "gameplay 1100 combo",
    "gameplay 1200 combo",
    "gameplay 1300 combo",
    "gameplay 1400 combo",
    "gameplay 1500 combo",
    "gameplay 1600 combo",
    "gameplay 1700 combo",
    "gameplay 1800 combo",
    "gameplay 1900 combo",
    "gameplay 2000 combo",
    "gameplay 2100 combo",
    "gameplay 2200 combo",
    "gameplay 2300 combo",
    "gameplay 2400 combo",
    "gameplay 2500 combo",
    "gameplay 2600 combo",
    "gameplay 2700 combo",
    "gameplay 2800 combo",
    "gameplay 2900 combo",
    "gameplay 3000 combo",
];

/// Every sheet's hand-written part, in the order the page lists them.
pub fn situations() -> Vec<Situation> {
    vec![
        // ---------------------------------------------------------- play
        Situation {
            id: "ready",
            title: "Ready",
            kind: "ready",
            lines: &["gameplay ready"],
            when_today: Some(
                "On the play's first frame, 0.03 s after it, only where there is room before the first note: with here we go, only if ready ends by the time here we go must start (here we go ends 0.5 s before the first note); where the pack has no here we go, only if ready ends 0.5 s before the first note. No room: not said at all.",
            ),
            saw: "The play screen has just appeared. No note has been judged yet.",
            not_assume: &[
                "That here we go follows it (it is skipped where it does not fit).",
                "That this is a first attempt (a quick restart says restart instead).",
                "That it is a solo play: in a battle stage the stage's opening line takes its place.",
            ],
            late_today: Some("Never late: placed, never queued."),
            often_today: Some("Once a play."),
            show: "show-play-life",
            ..BLANK
        },
        Situation {
            id: "restart",
            title: "Restart",
            kind: "restart",
            lines: &["gameplay restart"],
            when_today: Some(
                "In ready's place, on the first frame after a quick restart (R or the backslash held, or pressed twice), with ready's room rules.",
            ),
            saw: "They threw the attempt away and started the same chart again at once, without the start prompt.",
            not_assume: &[
                "Why they restarted: a bad start, a wrong setting, or practice.",
                "That the attempt before was bad, or how far it got.",
            ],
            late_today: Some("Never late: placed, never queued."),
            often_today: Some("Once a restart."),
            before: Some(
                "A quit's or a restart's stop has just ended whatever was speaking (today with no fade on the web, 5 ms on desktop).",
            ),
            show: "quit-and-restart",
            ..BLANK
        },
        Situation {
            id: "here_we_go",
            title: "Here we go",
            kind: "here_we_go",
            lines: &["gameplay here we go normal"],
            when_today: Some(
                "Placed to end 0.5 s before the first note: it starts at the first note's time less 0.5 s less its own length, and only if that is not before the play's start. Where its sound was not decoded in time, it is placed after ready if it still fits.",
            ),
            saw: "The notes are about to arrive at the receptors.",
            not_assume: &[
                "That ready was said before it.",
                "A long lead-in: a long take starts earlier, and a take longer than the lead-in is not said at all. Keep it short.",
            ],
            late_today: Some("Never late: placed, never queued."),
            often_today: Some("Once a play, a stage's too."),
            show: "show-play-life",
            ..BLANK
        },
        Situation {
            id: "comment_hot",
            title: "Comment: full life",
            kind: "comment_hot",
            lines: &["gameplay comment hot"],
            when_today: Some(
                "Every 10 s of the gated clock while dancing, when the life gauge is full (100%). A gated clock counts the seconds of the play (from its start, before the first note, at most 0.25 s a frame) and is reset by every gated line said; so with 10 s or more before the first note, the first comment comes at the first note.",
            ),
            when_proposed: Some(
                "Under DDI, in a play of one's own, the evaluation's remarks took over this line in step 4 (O14, decided 2026-12-15; the switch made 2026-12-18), with no player setting: it is what Strong and On fire say where a pack lacks their own lines. Other rulesets keep today's rule. Never in a battle stage (O15).",
            ),
            saw: "Nothing in particular just happened; their life gauge is full right now.",
            not_assume: &[
                "Accuracy: a full gauge comes with many middling judgments too. Under DDI it means full life, not precise play.",
                "A combo, or that anything just went well.",
                "That a comment was heard 10 s ago (the clock is shared with combo lines).",
            ],
            late_today: Some("Said 0.03 s after the frame; never late, never queued."),
            often_today: Some(
                "At most one comment in 10 s, and none within 10 s after any gated line. Left out of a battle stage today (its routine lines are).",
            ),
            show: "show-play-life",
            ..BLANK
        },
        Situation {
            id: "comment_good",
            title: "Comment: life neither full nor in danger",
            kind: "comment_good",
            lines: &["gameplay comment good"],
            when_today: Some(
                "Every 10 s of the gated clock while dancing, when the life gauge is below full and not in danger (DDI's danger is life under 20%).",
            ),
            when_proposed: Some(
                "Under DDI, in a play of one's own, it is what the evaluation's Even says where a pack lacks its own line, since step 4 (O14, decided 2026-12-15; the switch made 2026-12-18). Never in a battle stage (O15).",
            ),
            saw: "Nothing in particular; their gauge is somewhere between danger and full.",
            not_assume: &[
                "That they are doing well, or badly: anything from a near miss of full life to just above danger.",
                "That anything just happened.",
            ],
            late_today: Some("Said 0.03 s after the frame; never late, never queued."),
            often_today: Some(
                "At most one comment in 10 s, and none within 10 s after any gated line. Left out of a battle stage today (its routine lines are).",
            ),
            show: "show-play-life",
            ..BLANK
        },
        Situation {
            id: "danger",
            title: "Comment: life in danger",
            kind: "danger",
            lines: &["gameplay comment danger"],
            when_today: Some(
                "Every 10 s of the gated clock while dancing, when the gauge is in danger (DDI: life above 0 and under 20%; another ruleset: its own gauge's danger) and failing is not Off.",
            ),
            saw: "Their life gauge is low and shows danger.",
            not_assume: &[
                "That they will fail, or that they are about to.",
                "What made the life drop.",
                "That it is heard at all with failing Off (it is not).",
            ],
            late_today: Some("Said 0.03 s after the frame; never late, never queued."),
            often_today: Some(
                "At most one comment in 10 s, and none within 10 s after any gated line. Left out of a battle stage today (life critical speaks there).",
            ),
            show: "show-play-life",
            ..BLANK
        },
        Situation {
            id: "oni",
            title: "Comment on a gauge of lives",
            kind: "oni",
            lines: &["gameplay comment oni"],
            when_today: Some(
                "Every 10 s of the gated clock while dancing, on a gauge of lives (a battery): this line first, else the life's comment (hot, danger or good) where the pack lacks it.",
            ),
            saw: "They are playing on a gauge of a few lives, where each mistake costs one.",
            not_assume: &[
                "How many lives are left (last life and life lost say that).",
                "That anything just happened.",
            ],
            late_today: Some("Said 0.03 s after the frame; never late, never queued."),
            often_today: Some(
                "At most one comment in 10 s, and none within 10 s after any gated line.",
            ),
            show: "show-play-lives",
            ..BLANK
        },
        Situation {
            id: "milestone",
            title: "Combo milestones, 100 to 1000",
            kind: "milestone",
            lines: HUNDREDS,
            when_today: Some(
                "In the frame the combo reaches a count the pack has a line for (any count; the highest one reached that frame), else the frame it crosses a hundred (100, 200 and so on). One combo line a frame; a frame that loses a life says no combo line.",
            ),
            saw: "The combo counter on the screen has just shown this number.",
            not_assume: &[
                "That it lands on the note that made it: under the draft it may wait up to its window behind another line.",
                "That the combo is still unbroken when it is heard: a miss right after it draws combo stopped or the retort, which may cut it.",
                "A full combo, or that the play is going well otherwise.",
            ],
            late_today: Some(
                "Never late today: said at once or dropped. Dropped if any gated line started less than 2 s before.",
            ),
            often_today: Some(
                "Once a hundred; dropped within 2 s of any gated line. In a battle stage it waits up to 1 s behind a battle line, else is dropped.",
            ),
            show: "draft-combo-end",
            ..BLANK
        },
        Situation {
            id: "milestone_past_1000",
            title: "Combo milestones past 1000",
            kind: "milestone",
            lines: PAST_1000,
            when_today: Some(
                "As the hundreds to 1000: the combo reaching a count the pack has a line for. A hundred past 1000 with no line of its own says combo overflow instead.",
            ),
            saw: "The combo counter has just shown this number, past a thousand.",
            not_assume: &[
                "That the pack's other counts exist: most packs have none past 1000 but combo overflow.",
                "That the combo is still unbroken when it is heard.",
            ],
            late_today: Some("As the hundreds: said at once or dropped."),
            often_today: Some("Once a count; gated as the hundreds."),
            show: "show-play-full-combo",
            ..BLANK
        },
        Situation {
            id: "combo_overflow",
            title: "Combo overflow",
            kind: "milestone",
            lines: &["gameplay combo overflow"],
            when_today: Some(
                "Each hundred past 1000 that the pack has no line of its own for (1100, 1200…, where the pack lacks gameplay 1100 combo).",
            ),
            saw: "The combo has passed another hundred, beyond a thousand.",
            not_assume: &[
                "Which hundred it is: it stands for every one of them.",
                "That the combo is still unbroken when it is heard.",
            ],
            late_today: Some("As a combo line: said at once or dropped."),
            often_today: Some("At most once a hundred; gated as any combo line."),
            show: "show-play-full-combo",
            ..BLANK
        },
        Situation {
            id: "combo_broken",
            title: "Combo stopped",
            kind: "combo_broken",
            lines: &["gameplay combo stopped"],
            when_today: Some(
                "In the frame the combo goes from more than 50 to less than 50 (a miss, a hold let go, or a mine where the rules break the combo). A combo of exactly 50 broken says nothing; nor does a frame that loses a life.",
            ),
            when_proposed: Some(
                "An Urgent moment, worth saying for a short window; it cuts a remark being said (a milestone). One mistake, one line: where the retort is due and the pack has it, the retort is said instead and this is told by it.",
            ),
            saw: "Their combo counter has just gone back to zero.",
            not_assume: &[
                "That it was a miss: a hold let go or a mine break it too.",
                "That the combo was long: 51 is enough.",
                "That they are in trouble, or failing.",
                "That it is heard at the very note: up to its window late.",
            ],
            late_today: Some("Said at once or dropped (gated, 2 s)."),
            often_today: Some("Dropped within 2 s of any gated line."),
            show: "draft-combo-end",
            ..BLANK
        },
        Situation {
            id: "life_lost",
            title: "Life lost",
            kind: "life_lost",
            lines: &["gameplay life lost"],
            when_today: Some(
                "On a gauge of lives, in the frame it loses one and more than one is left (the one that fails the play says failed instead). It takes the frame from the combo lines.",
            ),
            saw: "A life just went from their gauge of lives.",
            not_assume: &["How many are left.", "Which judgment cost it."],
            late_today: Some("Said at once or dropped (gated, 2 s)."),
            often_today: Some(
                "Dropped within 2 s of any gated line. Left out of a battle stage today.",
            ),
            show: "show-play-lives",
            ..BLANK
        },
        Situation {
            id: "last_life",
            title: "Last life",
            kind: "last_life",
            lines: &["gameplay last life"],
            when_today: Some(
                "On a gauge of lives, in the frame it drops to one. Said at once, whatever the gated clock says, and resets it.",
            ),
            saw: "Their gauge of lives is down to its last one.",
            not_assume: &["That they will fail."],
            late_today: Some("Never late: said at once, over whatever is speaking."),
            often_today: Some("Once a play. Left out of a battle stage today."),
            show: "show-play-lives",
            ..BLANK
        },
        Situation {
            id: "full_combo",
            title: "Full combo, as the last note is judged",
            kind: "full_combo",
            lines: &[
                "gameplay full combo w1",
                "gameplay full combo w2",
                "gameplay full combo w3",
                "gameplay full combo",
            ],
            when_today: Some(
                "As the play ends with a full combo, 0.03 s after the frame: w1 when every judgment was the best, w2 when nothing was worse than the second, w3 the third, the plain one otherwise (each falls back to the plain one). Cleared follows at its voiced end.",
            ),
            when_proposed: Some(
                "Under DDI, not said: the lamp's line is said in its place (the maintainer's decision of 2026-12-15); its folders are the lamp lines' first fallbacks for a StepMania-family pack (decided 2026-12-16), so such a pack's end stays as today's, cleared no longer after it. Under the other rulesets, as today.",
            ),
            saw: "The last note has just been judged and the combo was never broken.",
            not_assume: &[
                "The grade or the score.",
                "That the chart was hard.",
                "That cleared has been said (it comes after).",
            ],
            late_today: Some(
                "Not late in a solo play. In a battle stage it waits up to 1 s behind a battle line, else is dropped.",
            ),
            often_today: Some("Once a play."),
            show: "show-play-full-combo",
            decided: true,
            ..BLANK
        },
        Situation {
            id: "cleared",
            title: "Cleared",
            kind: "cleared",
            lines: &["gameplay cleared"],
            when_today: Some(
                "As the play ends not failed: 0.03 s after the frame, or after the full combo line's voice where one was said.",
            ),
            when_proposed: Some(
                "Under DDI (the maintainer's decisions of 2026-12-15 and 2026-12-16): at the end moment for a plain Clear and for Absolute Dito (\"B makes sense now\"), the grade's own line saying the rest as it lands; never after a lamp's line, which stands alone; in a lamp line's place where the pack has none, its last fallback. In a battle stage the play's highest mark is said in its place where it has one.",
            ),
            saw: "The song has just ended and they got through it.",
            not_assume: &[
                "A good grade: a clear can be by a hair.",
                "A full combo.",
                "In a battle stage, that they won: the stage's outcome may be said instead.",
                "Under DDI, that the play was plain: Absolute Dito, the best play there is, says it too, and so does a lamp whose line the pack lacks.",
            ],
            late_today: Some(
                "Not late in a solo play. In a stage it waits up to 1 s, else is dropped, and is skipped where the stage's outcome was said or the pack has the outcome lines the results will say.",
            ),
            often_today: Some("Once a play."),
            show: "show-play-full-combo",
            decided: true,
            ..BLANK
        },
        Situation {
            id: "failed",
            title: "Failed",
            kind: "failed",
            lines: &["gameplay failed"],
            when_today: Some(
                "In the frame the play fails (life runs out with failing on), 0.03 s after it. Its sound carries on into the results.",
            ),
            saw: "Their life ran out; the play is over.",
            not_assume: &[
                "That they quit (a quit has its own line on the results).",
                "How far into the song they got.",
            ],
            late_today: Some("Never late in a solo play; in a stage as cleared."),
            often_today: Some("Once a play."),
            show: "show-play-life",
            ..BLANK
        },
        // ------------------------------------------------- the draft, play
        Situation {
            id: "remark_rough",
            title: "The evaluation: rough (decided)",
            kind: "remark_rough",
            lines: &["gameplay remark rough"],
            when_proposed: Some(
                "Once in each stretch while the evaluation's form is Rough: under 60%, from the form settling in Rough until it settles in another band (item 28, decided 2026-12-18; a long bad passage gets one word of encouragement and then quiet). Our own announcer has mild, encouraging takes for it since round S9; a pack without the folder says nothing then, and every pack with it is held to the same rule. The form is the points of the last eight bars (four beats) that had notes against the most they could give; it moves only after two bars in a row end on the other side of a band (into the second one's). A remark is said only where the last bar ended agrees with the form, else it waits and says the form of then (item 30, decided for now 2026-12-18). Under DDI, in a play of one's own, at once, with no player setting (O14, decided 2026-12-15; item 31, the switch, made 2026-12-18); never in a battle stage (O15), danger and oni stay the life's. Spaced as the comments are. Every number is provisional.",
            ),
            saw: "For a little while many of their steps have been off or missed. Nothing on the screen says so.",
            not_assume: &[
                "That their life is low or that they may fail (that is danger's).",
                "A single mistake: it is a trend over bars.",
                "That they know they are playing badly.",
                "What they usually score (there may be no expectation at all).",
            ],
            before: Some(
                "Never right after another comment or remark: the director's spacing keeps them apart.",
            ),
            show: "remark-rough-once",
            decided: true,
            ..BLANK
        },
        Situation {
            id: "remark_even",
            title: "The evaluation: even (decided)",
            kind: "remark_even",
            lines: &["gameplay remark even"],
            when_proposed: Some(
                "Now and then while the evaluation's form is Even: from 60%, in comment good's place. The form is the points of the last eight bars (four beats) that had notes against the most they could give; it moves only after two bars in a row end on the other side of a band (into the second one's). A remark is said only where the last bar ended agrees with the form, else it waits and says the form of then (item 30, decided for now 2026-12-18). Under DDI, in a play of one's own, at once, with no player setting (O14, decided 2026-12-15; item 31, the switch, made 2026-12-18); never in a battle stage (O15), danger and oni stay the life's. Spaced as the comments are. Every number is provisional.",
            ),
            saw: "For a little while their steps have been fair to good.",
            not_assume: &[
                "That they are doing well or badly.",
                "That anything just happened.",
            ],
            before: Some(
                "Never right after another comment or remark: the director's spacing keeps them apart.",
            ),
            show: "draft-remarks",
            decided: true,
            ..BLANK
        },
        Situation {
            id: "remark_strong",
            title: "The evaluation: strong (decided)",
            kind: "remark_strong",
            lines: &["gameplay remark strong"],
            when_proposed: Some(
                "Now and then while the evaluation's form is Strong: from 89%, DDI's S (item 29, decided for now 2026-12-18), in comment hot's place. The form is the points of the last eight bars (four beats) that had notes against the most they could give; it moves only after two bars in a row end on the other side of a band (into the second one's). A remark is said only where the last bar ended agrees with the form, else it waits and says the form of then (item 30, decided for now 2026-12-18). Under DDI, in a play of one's own, at once, with no player setting (O14, decided 2026-12-15; item 31, the switch, made 2026-12-18); never in a battle stage (O15), danger and oni stay the life's. Spaced as the comments are. Every number is provisional.",
            ),
            saw: "For a little while their steps have been very good.",
            not_assume: &[
                "A full combo, or that the combo is long.",
                "A best on this chart (there may be none).",
                "That it lasts: a mistake may follow at once, and draw the retort.",
            ],
            before: Some(
                "Never right after another comment or remark: the director's spacing keeps them apart.",
            ),
            show: "draft-remarks",
            decided: true,
            ..BLANK
        },
        Situation {
            id: "remark_on_fire",
            title: "The evaluation: on fire (decided)",
            kind: "remark_on_fire",
            lines: &["gameplay remark on fire"],
            when_proposed: Some(
                "Now and then while the evaluation's form is On fire: from 98%, in comment hot's place. The form is the points of the last eight bars (four beats) that had notes against the most they could give; it moves only after two bars in a row end on the other side of a band (into the second one's). A remark is said only where the last bar ended agrees with the form, else it waits and says the form of then (item 30, decided for now 2026-12-18). Under DDI, in a play of one's own, at once, with no player setting (O14, decided 2026-12-15; item 31, the switch, made 2026-12-18); never in a battle stage (O15), danger and oni stay the life's. Spaced as the comments are. Every number is provisional.",
            ),
            saw: "For a little while nearly every step has been spot on.",
            not_assume: &[
                "No mistakes at all: 98% is not 100%.",
                "A best on this chart.",
                "That it lasts: a mistake may follow at once, and draw the retort.",
            ],
            before: Some(
                "Never right after another comment or remark: the director's spacing keeps them apart.",
            ),
            show: "draft-remarks",
            decided: true,
            ..BLANK
        },
        Situation {
            id: "spot_clean",
            title: "Trouble spot ended clean (proposed)",
            kind: "spot_clean",
            lines: &["gameplay spot clean"],
            when_proposed: Some(
                "At the end of a trouble spot of this chart with no error inside it, once its last step can no longer be missed. An error is relative to the player (O9, decided 2026-12-15): any judgment worse than their usual floor on this chart (the worst judgment still within 90% of its notes over their last five plays of it, never below the lowest hit: a miss is always an error), and a hold let go or a mine stepped on always; clean is relative the same way. A four-beat part is a trouble part where at least three kept plays reached it, two of the last three that did had an error in it, and its error rate is at least twice the player's mean part rate on this chart. The kept plays are the last 20 of this chart under the same rules, judged again from their inputs off the frame when song select shows the song, each counted up to where it ended, a clear, a fail or a quit, its last passage included; a play is left out only as an outlier (O8, decided): its timing shifted far from the others', its errors far above its own usual, or its score far below the player's skill where that is known. A spot is two or more trouble parts in a row (joined across one clean part), at most 16 beats; at most three spots a chart, the worst kept. In a play of one's own, not an autoplay, a replay's fresh telling, a battle or calibration. Before a spot, the warning (O7, decided: supported, silent where a pack has no line); for a spot failed, nothing. A mistake after it, while it is said or just after, never draws the retort (round S9B, the maintainer's of 2026-12-19: the spot was cleared, which a later mistake does not take back): it is told as with no praise before it, the combo stopped cutting it where the combo was long enough. Every number here is proposed (round S6, `trouble-spots-v0`).",
            ),
            saw: "They have just played cleanly through a part of this chart where they usually make mistakes. The screen does not mark the part.",
            not_assume: &[
                "Which part it was, or that the player knows it was a known trouble spot: never name it.",
                "That it was the hardest part of the chart.",
                "A full combo, or that the rest of the play went well.",
                "That it is the first time (that is spot clean first's).",
            ],
            show: "show-spots",
            ..BLANK
        },
        Situation {
            id: "spot_clean_first",
            title: "Trouble spot clean for the first time (proposed)",
            kind: "spot_clean_first",
            lines: &["gameplay spot clean first"],
            when_proposed: Some(
                "As spot clean, when none of the plays read for it (the last 20 kept) went through this spot clean. Where a pack lacks it, spot clean. As spot clean, never answered by the retort (round S9B). Proposed: as spot clean's.",
            ),
            saw: "For the first time in their kept plays, they got through a part of this chart that always tripped them.",
            not_assume: &[
                "Which part it was: never name it.",
                "That they cleared the chart, or will.",
                "How many tries it took.",
            ],
            show: "show-spots",
            ..BLANK
        },
        Situation {
            id: "spot_ahead",
            title: "A trouble spot ahead (decided: supported; our own announcer's a main line, proposed)",
            kind: "spot_ahead",
            lines: &["gameplay spot ahead"],
            when_proposed: Some(
                "Before a trouble spot of this chart (as spot clean's sheet says how a spot is found), timed so that its voice ends four beats before the spot's first note, counted by the chart's own timing there (a tempo change, a stop or a delay among those beats counts as the chart has it), but never less than 1.0 s nor more than 2.0 s before it as heard: a fast tempo or a warp over the beats gives 1.0 s, a slow tempo or a stop among them 2.0 s, and after a stop longer than that right before the spot the voice ends inside the stop (round S9B, the maintainer's feedback of 2026-12-19, \"measure from when the spoken line is expected to end and maybe use the beats to help (but not replace) with the time count\"; the rule accepted by them that day, its numbers theirs to tune by ear). It is raised that far ahead and the length of the voice of the take it would be said with more, so a longer take starts earlier. Behind another line it waits no later than the spot less its own voice, else it is not said; a spot too near the play's start is warned as the steps begin where it can still end before the spot, else not at all. Its own line, no fallback: silent where a pack has none; our own announcer says it as one of its main lines, with no switch (round R5D, proposed: the maintainer's lean of 2026-12-18; from round S6c it was said only with an Extra lines parameter on, off by default). In the game since step 6 (round S6b; until round S9B raised 4 s before the spot's first note), only where the voice has the line (no moment otherwise); never where a play has no spots (a battle stage, a playtest). Its class (event) and sense (neutral) are the draft's proposal (plan section 2.14).",
            ),
            saw: "Nothing yet: they are a second or two from a part of this chart where they usually make mistakes. The screen does not mark it.",
            not_assume: &[
                "Which part it is, or how long: never name it.",
                "That they will fail it, or that they know it is coming.",
                "That they have time to react: it may end just before the spot's first note.",
            ],
            before: Some("Often nothing: it is raised in the play's flow, not after a line."),
            show: "spot-ahead",
            decided: true,
            ..BLANK
        },
        Situation {
            id: "comeback",
            title: "The comeback (decided)",
            kind: "comeback",
            lines: &["gameplay comeback"],
            when_proposed: Some(
                "The maintainer's rule (O12, decided 2026-12-15), read from the life gauge: after a near fail, life below the gauge's danger line (20%) for 4 s in all within the last 15 s, or falling below 10% at any point (2026-12-17), life held above 50% for 8 s; a fall to 50% or under starts that count again, and the climb may take as long as it takes. Both counts run only while notes are coming: a gap of more than 2 s between two notes stops them. One a near fail, at most two a play. Not where the play cannot fail, on a gauge with no danger line or a gauge of lives, nor in a battle stage for now. No danger line need have been said before it. 4, 15 and 8 s are to be tuned by ear, the 2 s gap too.",
            ),
            saw: "They nearly failed: their gauge sat near empty for a while, or all but ran out for a moment. Then they found their pace again, and the gauge has stayed above half for the last several seconds.",
            not_assume: &[
                "That they will clear the chart: the gauge may fall again.",
                "That a danger line was said before it (it may have been dropped, or the pack has none).",
                "That the recovery just happened: it held for 8 s, so the climb was a while ago.",
                "Accuracy: the gauge can climb with middling judgments.",
            ],
            show: "comeback",
            decided: true,
            ..BLANK
        },
        Situation {
            id: "retort",
            title: "The retort (decided)",
            kind: "retort",
            lines: &["gameplay retort"],
            when_proposed: Some(
                "Raised by the director when a mistake (what breaks the combo; under DDI also a life loss of 10 or more) lands while a praise line is being said, or up to 0.4 s after its voice ends (O5, decided 2026-12-15); never a trouble spot's clean line, spot clean or spot clean first (round S9B, the maintainer's of 2026-12-19: the spot was cleared all the same), whatever sense a pack gives it. Where it is due and the pack has it, it is said instead of combo stopped (one mistake, one line). It cuts the praise line (O4, decided 2026-12-15), with the cut's fade, but never before half the praise's voice has been heard (round S3c, the maintainer's \"halfway\" of 2026-12-18, a number to adjust): a mistake earlier draws it then, and it waits till that point; an urgent line or the play's end coming meanwhile takes the praise and the retort is not said.",
            ),
            saw: "They made a mistake while the announcer was praising them; that praise line has just been cut short, at least half of it heard.",
            not_assume: &[
                "Which praise it answers: a milestone, a strong remark, a full combo line (never a spot clean, since round S9B).",
                "What the mistake was (a miss, a hold let go, a mine).",
                "That the combo was long, or broken at all (a life lost under DDI draws it too).",
                "That the praise line was heard to its end: it was cut, or had just ended.",
            ],
            before: Some("Always a praise line, cut short or just ended."),
            show: "draft-retort",
            decided: true,
            ..BLANK
        },
        // ------------------------------------------------------- results
        Situation {
            id: "quit",
            title: "Results after a quit",
            kind: "quit",
            lines: &["evaluation quit"],
            when_today: Some(
                "On the results of a play that was quit (Escape held or pressed twice, the quit button), as they open (a quit has no grade to reveal); alone, nothing after it. In a battle stage too.",
            ),
            saw: "They left the play before its end; the results show QUIT, not a grade.",
            not_assume: &[
                "Why they quit, or that it went badly.",
                "That they will try again.",
            ],
            late_today: Some("Said 0.03 s after the results' line is due."),
            often_today: Some("Once."),
            show: "show-results-quit",
            ..BLANK
        },
        Situation {
            id: "first_clear",
            title: "First clear",
            kind: "first_clear",
            lines: &["evaluation first clear"],
            when_today: Some(
                "On the results, first of the list: the play was not failed and no earlier kept play of this chart, under the same rules, was a clear. Needs the earlier plays: never for a replay, autoplay, calibration, a playtest, the CPU or a battle stage.",
            ),
            saw: "They have just cleared this chart for the first time; the grade has landed.",
            not_assume: &[
                "A good grade.",
                "That it is their first play of the chart: they may have failed it many times.",
            ],
            late_today: Some("Said once the grade lands (where the results wait for it)."),
            often_today: Some(
                "Once, and only one of the results' lines is said (the first the pack has).",
            ),
            show: "reveal-low",
            ..BLANK
        },
        Situation {
            id: "new_record",
            title: "New record",
            kind: "new_record",
            lines: &["evaluation new record"],
            when_today: Some(
                "On the results, second in the list: earlier plays of this chart under the same rules exist and the score beats their best. Also last in the list on a first play, where nothing before it speaks. Never for a replay, autoplay, calibration, a playtest, the CPU or a battle stage.",
            ),
            saw: "Their score is their best on this chart; the grade has landed.",
            not_assume: &[
                "That earlier plays exist (a first play's record says it too, where the pack has no grade line).",
                "By how much it beat the best.",
                "A higher grade than before.",
            ],
            late_today: Some("Said once the grade lands."),
            often_today: Some("Once, as the first the pack has of the results' list."),
            show: "reveal-top",
            ..BLANK
        },
        Situation {
            id: "full_combo_result",
            title: "Results: full combo",
            kind: "full_combo_result",
            lines: &[
                "evaluation full combo w1",
                "evaluation full combo w2",
                "evaluation full combo w3",
                "evaluation full combo w4",
            ],
            when_today: Some(
                "On the results, third in the list, a play not failed with a full combo of that kind: w1 every judgment the best, w2 nothing worse than the second, w3 the third, w4 a plain full combo where the rules keep the combo on the fourth judgment.",
            ),
            when_proposed: Some(
                "Under DDI, not said on the results: no lamp line is said there (the maintainer's decision of 2026-12-15); these folders are the lamp lines' last fallbacks at the play's end. Under the other rulesets, as today.",
            ),
            saw: "The results show a full combo; the grade has landed.",
            not_assume: &[
                "A new record or a first clear (those come first where they apply).",
                "The grade.",
            ],
            late_today: Some("Said once the grade lands."),
            often_today: Some("Once, as the first the pack has of the results' list."),
            show: "stress-results",
            decided: true,
            ..BLANK
        },
        Situation {
            id: "grade",
            title: "Results: the grade",
            kind: "grade",
            lines: &[
                "evaluation aaaaa",
                "evaluation aaaa",
                "evaluation aaa",
                "evaluation aa",
                "evaluation a",
                "evaluation b",
                "evaluation c",
                "evaluation d",
                "evaluation e",
                "evaluation f",
            ],
            when_today: Some(
                "On the results, fourth in the list: the grade as one of StepMania's seven, aaaa (best) to d, and e for a failed play. Under DDI: Absolute Dito and Absolute Bot aaaa, SSS aaa, SS aa, S a, A b, B c, C and D d. Other rules by letter, or by place. aaaaa is never raised (only its own chain's head); f only as e's fallback.",
            ),
            saw: "The grade has just landed on the results.",
            not_assume: &[
                "The letter's name: the same line stands for different letters under different rules. Say how it went, not what it is called.",
                "That nothing better was said: only one results line is said, the first the pack has.",
            ],
            late_today: Some("Said once the grade lands."),
            often_today: Some("Once, as the first the pack has of the results' list."),
            show: "reveal-low",
            ..BLANK
        },
        Situation {
            id: "cheer",
            title: "Cheer",
            kind: "cheer",
            lines: &["evaluation cheer"],
            when_today: Some(
                "2.5 s after the results' line starts, where a line was said and the grade is aa or better (under DDI, SS or better); never after a quit.",
            ),
            when_proposed: Some(
                "Queued after the results' line's voiced end rather than at a fixed 2.5 s, never over it.",
            ),
            saw: "A high grade, and the announcer has just said so.",
            not_assume: &["Which line came before it."],
            late_today: Some(
                "At 2.5 s after the line's start, whatever its length: today it may overlap a long line.",
            ),
            often_today: Some("Once."),
            before: Some("Always the results' line (a record, a full combo or the grade)."),
            show: "reveal-top",
            proposed: false,
            decided: false,
        },
        // -------------------- the play's end, the lamp (decided 2026-12-15)
        Situation {
            id: "lamp_break_flag",
            title: "The play's end: Break Flag (the lamp)",
            kind: "end_lamp",
            lines: &["gameplay lamp break flag"],
            when_proposed: Some(LAMP_DECIDED),
            saw: "The last note has just been judged, and the play came to exactly one break (a Good, a Too late or a Miss, a mine stepped on, a hold or roll let go, or a stray press counted as a Boo); everything else kept the combo. Nothing on the field shows it (no full-combo effect is drawn): the results show BREAK FLAG in gold beside the grade as it lands.",
            not_assume: &[
                "That the combo broke: a hold let go or a Boo counts as the break but leaves the combo running, and the combo counter may show no break at all.",
                "Which judgment it was, or where.",
                "The grade or the score: the grade lands on the results 3 to 6 s later.",
                "That cleared follows to say the song is over: the lamp's line stands alone.",
            ],
            show: "lamp-break-flag-b",
            proposed: true,
            decided: true,
            ..BLANK
        },
        Situation {
            id: "lamp_full_combo",
            title: "The play's end: Full Combo (the lamp)",
            kind: "end_lamp",
            lines: &["gameplay lamp full combo"],
            when_proposed: Some(LAMP_DECIDED),
            saw: "The last note has just been judged: no break, the worst judgment a Great, more than one of them. Nothing on the field shows it (no full-combo effect is drawn): the results show FULL COMBO beside the grade as it lands.",
            not_assume: &[
                "A high grade: a full combo of Greats may be an A or lower.",
                "The grade or the score: the grade lands on the results 3 to 6 s later.",
                "That cleared follows to say the song is over: the lamp's line stands alone.",
            ],
            show: "lamp-full-combo-a",
            proposed: true,
            decided: true,
            ..BLANK
        },
        Situation {
            id: "lamp_great_flag",
            title: "The play's end: Great Flag (the lamp)",
            kind: "end_lamp",
            lines: &["gameplay lamp great flag"],
            when_proposed: Some(LAMP_DECIDED),
            saw: "The last note has just been judged: no break, exactly one Great, every other tap Glorious or better: one judgment short of a Glorious Full Combo. Nothing on the field shows it (no full-combo effect is drawn): the results show GREAT FLAG beside the grade as it lands.",
            not_assume: &[
                "Where the one Great was.",
                "That they know the flag's name: say what it means (one away from the next full combo).",
                "The grade or the score: the grade lands on the results 3 to 6 s later.",
                "That cleared follows to say the song is over: the lamp's line stands alone.",
            ],
            show: "lamp-great-flag-s",
            proposed: true,
            decided: true,
            ..BLANK
        },
        Situation {
            id: "lamp_glorious_full_combo",
            title: "The play's end: Glorious Full Combo (the lamp)",
            kind: "end_lamp",
            lines: &["gameplay lamp glorious full combo"],
            when_proposed: Some(LAMP_DECIDED),
            saw: "The last note has just been judged: no break, the worst judgment a Glorious, more than one of them. Nothing on the field shows it (no full-combo effect is drawn): the results show GLORIOUS FULL COMBO beside the grade as it lands.",
            not_assume: &[
                "The grade: SS and SSS both come with it.",
                "The grade or the score: the grade lands on the results 3 to 6 s later.",
                "That cleared follows to say the song is over: the lamp's line stands alone.",
            ],
            show: "lamp-glorious-full-combo-sss",
            proposed: true,
            decided: true,
            ..BLANK
        },
        Situation {
            id: "lamp_glorious_flag",
            title: "The play's end: Glorious Flag (the lamp)",
            kind: "end_lamp",
            lines: &["gameplay lamp glorious flag"],
            when_proposed: Some(LAMP_DECIDED),
            saw: "The last note has just been judged: no break, exactly one Glorious, every other tap Amazing or better: one judgment short of an Amazing Full Combo. Nothing on the field shows it (no full-combo effect is drawn): the results show GLORIOUS FLAG beside the grade as it lands.",
            not_assume: &[
                "Where the one Glorious was.",
                "The grade or the score: the grade lands on the results 3 to 6 s later.",
                "That cleared follows to say the song is over: the lamp's line stands alone.",
            ],
            show: "lamp-glorious-flag-ss",
            proposed: true,
            decided: true,
            ..BLANK
        },
        Situation {
            id: "lamp_amazing_full_combo",
            title: "The play's end: Amazing Full Combo (the lamp)",
            kind: "end_lamp",
            lines: &["gameplay lamp amazing full combo"],
            when_proposed: Some(LAMP_DECIDED),
            saw: "The last note has just been judged: no break, every tap Amazing or better, but not every one Absolute (that would be Absolute Dito, which has no line at the play's end). Nothing on the field shows it (no full-combo effect is drawn): the results show AMAZING FULL COMBO beside the grade as it lands.",
            not_assume: &[
                "That it was perfect: Absolute Dito is the perfect play.",
                "The grade or the score: the grade lands on the results 3 to 6 s later.",
                "That cleared follows to say the song is over: the lamp's line stands alone.",
            ],
            show: "lamp-amazing-full-combo-sss",
            proposed: true,
            decided: true,
            ..BLANK
        },
        // ------------------- results, the grade's own (decided 2026-12-15)
        Situation {
            id: "grade_d",
            title: "Results: a D",
            kind: "grade",
            lines: &["evaluation grade d"],
            when_proposed: Some(GRADE_DECIDED),
            saw: "A D has just landed: they cleared, under 42 %. The wheel came to rest on the lowest letter.",
            not_assume: &[
                "That it was close to failing: a D covers every clear under 42 %.",
                "That it was their first try, or a hard chart.",
            ],
            show: "reveal-low",
            proposed: true,
            decided: true,
            ..BLANK
        },
        Situation {
            id: "grade_c",
            title: "Results: a C",
            kind: "grade",
            lines: &["evaluation grade c"],
            when_proposed: Some(GRADE_DECIDED),
            saw: "A C has just landed: 42 % to under 60 %.",
            not_assume: &["That it is better or worse than their last play: new record says that."],
            show: "lamp-clear-c",
            proposed: true,
            decided: true,
            ..BLANK
        },
        Situation {
            id: "grade_b",
            title: "Results: a B",
            kind: "grade",
            lines: &["evaluation grade b"],
            when_proposed: Some(GRADE_DECIDED),
            saw: "A B has just landed: 60 % to under 75 %.",
            not_assume: &["That it is better or worse than their last play: new record says that."],
            show: "lamp-break-flag-b",
            proposed: true,
            decided: true,
            ..BLANK
        },
        Situation {
            id: "grade_a",
            title: "Results: an A",
            kind: "grade",
            lines: &["evaluation grade a"],
            when_proposed: Some(GRADE_DECIDED),
            saw: "An A has just landed: 75 % to under 89 %.",
            not_assume: &[
                "A full combo: where there was one, the lamp's line at the play's end said it.",
                "That the next letter was near: near the next letter says that.",
            ],
            show: "lamp-full-combo-a",
            proposed: true,
            decided: true,
            ..BLANK
        },
        Situation {
            id: "grade_s",
            title: "Results: an S",
            kind: "grade",
            lines: &["evaluation grade s"],
            when_proposed: Some(GRADE_DECIDED),
            saw: "An S has just landed: 89 % to under 95 %.",
            not_assume: &[
                "A full combo: where there was one, the lamp's line at the play's end said it.",
            ],
            show: "lamp-great-flag-s",
            proposed: true,
            decided: true,
            ..BLANK
        },
        Situation {
            id: "grade_ss",
            title: "Results: an SS",
            kind: "grade",
            lines: &["evaluation grade ss"],
            when_proposed: Some(GRADE_DECIDED),
            saw: "An SS has just landed: 95 % to under 99 %. The cheer follows it.",
            not_assume: &[
                "A full combo: where there was one, the lamp's line at the play's end said it.",
            ],
            show: "lamp-glorious-flag-ss",
            proposed: true,
            decided: true,
            ..BLANK
        },
        Situation {
            id: "grade_sss",
            title: "Results: SSS (a top grade)",
            kind: "grade",
            lines: &["evaluation grade sss"],
            when_proposed: Some(GRADE_DECIDED),
            saw: "SSS has just landed: 99 % or more, after the longest wait the wheel has (5 s). The cheer follows it.",
            not_assume: &[
                "That it was perfect: Absolute Dito has its own line.",
                "A full combo: where there was one, the lamp's line at the play's end said it.",
            ],
            show: "lamp-amazing-full-combo-sss",
            proposed: true,
            decided: true,
            ..BLANK
        },
        Situation {
            id: "grade_absolute",
            title: "Results: Absolute Dito (the top grade)",
            kind: "grade",
            lines: &["evaluation grade absolute"],
            when_proposed: Some(GRADE_DECIDED),
            saw: "Absolute Dito has just landed: every tap and lift at the best judgment, no mine stepped on, every hold and roll held. It is the top lamp and the top grade at once (ABSOLUTE DITO beside it), and this one line says both. The play's end said cleared alone (decided 2026-12-16; in a battle stage its highest mark where it had one): no lamp line there for Absolute Dito, so this is the first word of it, after the longest wait the wheel has (5 s). Also an autoplay's or a CPU's (Absolute Bot), in a replay.",
            not_assume: &[
                "That a person played it: an autoplay's replay gets it too.",
                "That it is their first: first clear and new record say what is new.",
                "That the play's end told anything of it: it said cleared, as for a plain clear.",
            ],
            show: "lamp-absolute",
            proposed: true,
            decided: true,
            ..BLANK
        },
        Situation {
            id: "near_next",
            title: "Results: near the next letter",
            kind: "near_next",
            lines: &["evaluation near next"],
            when_proposed: Some(
                "Under DDI, after the grade's line, where the results' own next-grade hint (`next-hint-v1`) says the next letter was one change away (one more note at a tier or better, one Miss fewer, and so on: the hint's smallest step changes one note). In the results' order the maintainer decided on 2026-12-15 and 2026-12-16: the grade's line, then first clear or new record, then near next too where it applies (no longer at most one of the three), then the cheer. Never after SSS or Absolute Dito, never on a fail's or a quit's results, never in a battle stage.",
            ),
            saw: "The grade has just been said, maybe a first clear or a new record after it, and under it the results show one quiet line: the smallest change that would have given the next letter. Here it was one note.",
            not_assume: &[
                "Which letter is next, or what the change was: the screen says it.",
                "That they will play again.",
                "That nothing was said between it and the grade: a first clear or a new record may come first.",
            ],
            show: "lamp-full-combo-a",
            decided: true,
            ..BLANK
        },
        // -------------------------------------------------- song select
        Situation {
            id: "intro",
            title: "Song select's intro",
            kind: "intro",
            lines: &["select music intro"],
            when_today: Some(
                "Every time song select shows, after a play too. Its sound is waited for up to 1.5 s if it is not decoded yet, then dropped.",
            ),
            when_proposed: Some("A chart started while it speaks cuts it (section 2.8)."),
            saw: "The song list has just appeared, the preview of the song under the cursor starting.",
            not_assume: &[
                "That it is the first visit, or that they just finished a play.",
                "That it is heard to its end: starting a chart cuts it under the draft (today the comment plays over it, and the web stops it as the play takes the sound).",
            ],
            late_today: Some("Up to 1.5 s if its sound is not ready, else dropped."),
            often_today: Some("Every showing."),
            show: "draft-select",
            ..BLANK
        },
        Situation {
            id: "comment_new",
            title: "Song select: a chart never played",
            kind: "comment_new",
            lines: &["select music comment new"],
            when_today: Some(
                "When a chart is started (Enter or Start, not in a room) and it has no counted play (not autoplayed, not quit) under the rules in effect, with an assist or without (since step 5: 2.14 item 7, settled 2026-12-16), where none of the player model's comments applies (step 5, proposed); and in their place where a pack lacks theirs. Before the history is loaded, as before step 5: no best under these rules.",
            ),
            saw: "They chose a chart with no kept play under these rules and pressed Start.",
            not_assume: &[
                "That the song is new to them: another chart, or another ruleset, may have plays.",
                "That it is hard or easy.",
            ],
            late_today: Some("Up to 1.5 s if its sound is not ready."),
            often_today: Some("Once a chart started."),
            show: "draft-select",
            ..BLANK
        },
        Situation {
            id: "comment_repeat",
            title: "Song select: played this session",
            kind: "comment_repeat",
            lines: &["select music comment repeat"],
            when_today: Some(
                "When a chart is started and it was last played (with an assist or without, since step 5: 2.14 item 7) since the app started, first of StepMania's four, where none of the player model's comments applies (step 5, proposed); and in their place where a pack lacks theirs.",
            ),
            saw: "They chose a chart they already played since the game started.",
            not_assume: &[
                "That the last play went badly, or well.",
                "That it was the play just before.",
            ],
            late_today: Some("Up to 1.5 s if its sound is not ready."),
            often_today: Some("Once a chart started."),
            show: "stress-select",
            ..BLANK
        },
        Situation {
            id: "comment_hard",
            title: "Song select: a hard chart",
            kind: "comment_hard",
            lines: &["select music comment hard"],
            when_today: Some(
                "When a chart is started that was played but not this session, and the song's own meter is 10 or more. Since step 5 (proposed) only where the player model's stretch is Unknown (every ruleset but DDI, and DDI with too little known): a chart Fair says general instead, Comfortable and A stretch their own lines; and in their place where a pack lacks theirs, as StepMania's rule gives it.",
            ),
            saw: "They chose a chart with a high meter.",
            not_assume: &[
                "That it is hard for them: the meter is the song's, not theirs.",
                "That they never played it (they have).",
            ],
            late_today: Some("Up to 1.5 s if its sound is not ready."),
            often_today: Some("Once a chart started."),
            show: "stress-select",
            ..BLANK
        },
        Situation {
            id: "comment_general",
            title: "Song select: any other chart",
            kind: "comment_general",
            lines: &["select music comment general"],
            when_today: Some(
                "When a chart is started and none of the others apply; and in the player model's comments' place where a pack lacks theirs (step 5, proposed).",
            ),
            saw: "They chose a chart and pressed Start.",
            not_assume: &["Anything of the chart: it is what every other comment falls back to."],
            late_today: Some("Up to 1.5 s if its sound is not ready."),
            often_today: Some("Once a chart started."),
            show: "show-select-comments",
            ..BLANK
        },
        Situation {
            id: "comment_chasing",
            title: "Song select: chasing a better result (proposed)",
            kind: "comment_chasing",
            lines: &["select music comment chasing"],
            when_proposed: Some(
                "When a chart is started, first in the order (section 2.5, C4): its counted plays of the kind started (with an assist or not: 2.14 item 7, settled 2026-12-16) at least three, the third last within 30 days, the best score not improved in the last three, and the best within 3 points of percent of the next letter's floor (the plain gap, O10's A, decided 2026-12-15), or the chart Fair or A stretch for the player (under DDI). Letters only where a ruleset's are the same for every chart (DDI, ITG, SM5, DDR A and the like; not DDR X, Dancing☆Onigiri, or one with a single letter). On a start only (O6, decided 2026-12-15). Built in step 5 (round S5b, player-model-v0); every number proposed.",
            ),
            saw: "They chose a chart they have been trying to do better on lately.",
            not_assume: &[
                "That the next letter is close (a fair stretch is enough).",
                "That they will improve this time.",
                "That it is a favorite.",
            ],
            show: "show-select-comments",
            ..BLANK
        },
        Situation {
            id: "comment_favorite",
            title: "Song select: a favorite (proposed)",
            kind: "comment_favorite",
            lines: &["select music comment favorite"],
            when_proposed: Some(
                "When a chart is started of a song marked as a favorite (any of its charts), where chasing does not apply; under every ruleset. Never in a room or a shared song's list (no comment there). Built in step 5 (round S5b), proposed.",
            ),
            saw: "They chose a song they have marked with a heart.",
            not_assume: &[
                "That this chart is the one they like: favorites are by song.",
                "That they played it often.",
            ],
            show: "show-select-comments",
            ..BLANK
        },
        Situation {
            id: "comment_stretch",
            title: "Song select: a stretch (proposed)",
            kind: "comment_stretch",
            lines: &["select music comment stretch"],
            when_proposed: Some(
                "When a chart is started that the player model (player-model-v0, C2) rates A stretch or Out of reach for the player, where chasing and favorite do not apply; under DDI only (the lines are DDI's percents). The chart's own last five plays of the kind started decide where it has them: failed more often than finished, Out of reach; else the finished ones' median under 75%, A stretch. Else, unassisted, its level on the first scale it is rated on (the estimate, MSD's overall, the song's meter) where the player's level is known: their best percent on each of the last 50 charts they played under DDI without an assist and rated on that scale (a chart failed every time below both lines), a median per whole level made never rising with the level, where it crosses 90% (comfortable) and 75% (hard); A stretch up to 2 levels past the hard line, Out of reach beyond. Unknown with fewer than five charts on every scale it is rated on and no plays of its own: then today's comments, hard among them. Built in step 5 (round S5b); every number proposed.",
            ),
            saw: "They chose a chart above what they usually play comfortably.",
            not_assume: &[
                "That they will fail it.",
                "That they never played it.",
                "That the chart is hard in itself: it is hard for them.",
            ],
            show: "show-select-comments",
            ..BLANK
        },
        Situation {
            id: "comment_comfortable",
            title: "Song select: comfortable (proposed)",
            kind: "comment_comfortable",
            lines: &["select music comment comfortable"],
            when_proposed: Some(
                "When a chart is started that the player model rates Comfortable for the player (as stretch's sheet says how: its own plays' median from 90%, or its level at or under their comfortable line), where chasing and favorite do not apply; under DDI only. Built in step 5 (round S5b); every number proposed.",
            ),
            saw: "They chose a chart well within what they play comfortably.",
            not_assume: &[
                "That they played this chart before (the rating may come from the chart's level alone).",
                "That it is boring or too easy for them.",
            ],
            show: "show-select-comments",
            ..BLANK
        },
        // ------------------------------------------------------- battle
        Situation {
            id: "match_begin",
            title: "Battle: the match begins",
            kind: "match_begin",
            lines: &["battle match begin"],
            when_today: Some(
                "In ready's place as the match's first stage starts, with ready's room rules.",
            ),
            saw: "The first stage of a match has just started; the other players' fields are beside theirs.",
            not_assume: &["How many players there are, or who they are."],
            late_today: Some("Never late: placed as ready is."),
            often_today: Some("Once a match."),
            show: "show-match-not-won",
            ..BLANK
        },
        Situation {
            id: "stage_begin",
            title: "Battle: a stage begins",
            kind: "stage_begin",
            lines: &["battle stage begin"],
            when_today: Some(
                "In ready's place as a stage after the first starts (and the match's first and final stages' fallback).",
            ),
            saw: "A new stage of the match has just started.",
            not_assume: &["Which stage it is, or how the match stands."],
            late_today: Some("Never late: placed as ready is."),
            often_today: Some("Once a stage."),
            show: "stress-battle-stretch",
            ..BLANK
        },
        Situation {
            id: "final_stage",
            title: "Battle: the final stage",
            kind: "final_stage",
            lines: &["battle final stage"],
            when_today: Some("In ready's place as the match's last stage starts."),
            saw: "The last stage of the match has just started.",
            not_assume: &["Who leads the match."],
            late_today: Some("Never late: placed as ready is."),
            often_today: Some("Once a match."),
            show: "show-final-stage",
            ..BLANK
        },
        Situation {
            id: "life_critical",
            title: "Battle: life critical",
            kind: "life_critical",
            lines: &["battle life critical"],
            when_today: Some(
                "In a stage, once, when the player's gauge enters danger from not in danger (failing on, the stage not decided). A gauge in danger from the start never says it.",
            ),
            saw: "Their life gauge has just dropped into danger during a stage.",
            not_assume: &[
                "That they will go out.",
                "What hit them (a shock or their own misses).",
            ],
            late_today: Some(BATTLE_LATE),
            often_today: Some("Once a stage."),
            show: "stress-urgent-on-urgent",
            ..BLANK
        },
        Situation {
            id: "attack_incoming",
            title: "Battle: an attack is coming",
            kind: "attack_incoming",
            lines: &["battle attack incoming"],
            when_today: Some(
                "When an attack against the player is committed; dropped if it could not start before its first shock comes into view (the shock's time less the reading horizon). Not said again within 6 s of the last.",
            ),
            saw: "Shocks are on their way into their field; the warning shows by the receptors.",
            not_assume: &[
                "Who sent it.",
                "How many shocks, or when exactly they come.",
                "That they can avoid them.",
            ],
            late_today: Some(
                "As every battle line (at once where nothing speaks; after a combo or end line's voice; over a battle line of lower priority, both playing; dropped behind one of equal or higher priority), and dropped once it could no longer start before its first shock comes into view.",
            ),
            often_today: Some("At most once in 6 s."),
            show: "stress-battle-stretch",
            ..BLANK
        },
        Situation {
            id: "attack_launched",
            title: "Battle: the player's attack is sent",
            kind: "attack_launched",
            lines: &["battle attack launched"],
            when_today: Some(
                "When an attack of the player's own is committed (their power bar full).",
            ),
            saw: "Their power bar just emptied: an attack went to another player.",
            not_assume: &["Whom it went to.", "That it will hurt them."],
            late_today: Some(BATTLE_LATE),
            often_today: Some("Each attack sent."),
            show: "draft-stage-queue",
            ..BLANK
        },
        Situation {
            id: "steps",
            title: "Battle: a step up or down (Charts: Adaptive)",
            kind: "step_up",
            lines: &["battle step up", "battle step down"],
            when_today: Some(
                "At the boundary where the player's chart changes under Adaptive charts: up after bars of full life without a miss, down when life ran out. Waits up to 1 s behind a line being said, else dropped; no fallback.",
            ),
            saw: "Their chart has just changed to a harder (up) or easier (down) one; the new chart's notes begin.",
            not_assume: &[
                "That stepping down is a failure to scold: it is how the match keeps them in.",
                "The chart's name or level.",
            ],
            late_today: Some("Up to 1 s, then dropped."),
            often_today: Some("Each step."),
            show: "stress-battle-stretch",
            ..BLANK
        },
        Situation {
            id: "survivors",
            title: "Battle: players left",
            kind: "survivors",
            lines: &["battle survivors 4", "battle survivors 2"],
            when_today: Some(
                "When the number of players still in the stage reaches 4 or 2 (only the count reached, never one passed over; never at one, which decides the stage). Told to someone watching too.",
            ),
            saw: "Other players have gone out; this many are still in.",
            not_assume: &["That the player is among them: a spectator hears it too."],
            late_today: Some(BATTLE_LATE),
            often_today: Some("Once a count a stage."),
            show: "stress-ten-in-a-second",
            ..BLANK
        },
        Situation {
            id: "eliminated",
            title: "Battle: out of the stage",
            kind: "eliminated",
            lines: &["battle eliminated"],
            when_today: Some(
                "When the player's life runs out in a stage (once); it silences the same frame's life critical and players left.",
            ),
            saw: "Their life ran out; they are out of this stage and watch the rest.",
            not_assume: &["That the match is lost.", "Who won."],
            late_today: Some(BATTLE_LATE),
            often_today: Some("Once a stage."),
            show: "stress-urgent-on-urgent",
            ..BLANK
        },
        Situation {
            id: "stage_won",
            title: "Battle: the stage won",
            kind: "stage_won",
            lines: &["battle stage won"],
            when_today: Some(
                "When the stage is decided with the player alone first (everyone else out), during the play; or at the stage's results when its song ended with them alone first.",
            ),
            saw: "They won the stage, alone in first place.",
            not_assume: &[
                "That the song is over: an early win plays on (song finished comes at its end).",
                "That the match is won.",
            ],
            late_today: Some(BATTLE_LATE),
            often_today: Some("Once a stage."),
            show: "stress-battle-stretch",
            ..BLANK
        },
        Situation {
            id: "stage_not_won",
            title: "Battle: the stage not won",
            kind: "stage_not_won",
            lines: &["battle stage not won"],
            when_today: Some(
                "At the stage's results, once the room confirms it, when the player was still in at the song's end but not first.",
            ),
            saw: "They finished the stage but someone else won it.",
            not_assume: &["Their place.", "That they played badly."],
            late_today: Some(
                "Once the room confirms the stage, never over a play's end line still being said.",
            ),
            often_today: Some("Once a stage."),
            show: "reveal-stage",
            ..BLANK
        },
        Situation {
            id: "stage_drawn",
            title: "Battle: first place shared",
            kind: "stage_drawn",
            lines: &["battle stage drawn"],
            when_today: Some(
                "When the stage is decided with the player among several first, during the play or at its results.",
            ),
            saw: "They share first place of the stage with others.",
            not_assume: &["With how many."],
            late_today: Some(BATTLE_LATE),
            often_today: Some("Once a stage."),
            show: "show-drawn",
            ..BLANK
        },
        Situation {
            id: "song_finished",
            title: "Battle: the winner's song ends",
            kind: "song_finished",
            lines: &["battle song finished"],
            when_today: Some(
                "At the stage's results, after the player won the stage early and played on to the song's end (not after a quit).",
            ),
            saw: "They had already won the stage and have now played to the end of the song.",
            not_assume: &["That they kept playing well after winning."],
            late_today: Some("Once the room confirms the stage."),
            often_today: Some("Once a stage."),
            show: "show-final-stage",
            ..BLANK
        },
        Situation {
            id: "match_won",
            title: "Battle: the match won",
            kind: "match_won",
            lines: &["battle match won"],
            when_today: Some(
                "At the last stage's results, once the room confirms it, said in place of the stage's own end line where the pack has it.",
            ),
            saw: "The match is over and they won it.",
            not_assume: &["That they won the last stage."],
            late_today: Some("Once the room confirms the stage."),
            often_today: Some("Once a match."),
            show: "show-final-stage",
            ..BLANK
        },
        Situation {
            id: "match_not_won",
            title: "Battle: the match not won",
            kind: "match_not_won",
            lines: &["battle match not won"],
            when_today: Some("As match won, when someone else won the match."),
            saw: "The match is over and someone else won it.",
            not_assume: &["Their place in the match.", "That they lost every stage."],
            late_today: Some("Once the room confirms the stage."),
            often_today: Some("Once a match."),
            show: "show-match-not-won",
            ..BLANK
        },
        Situation {
            id: "match_drawn",
            title: "Battle: the match drawn",
            kind: "match_drawn",
            lines: &["battle match drawn"],
            when_today: Some("As match won, when the player shares the match's first place."),
            saw: "The match is over and they share first place.",
            not_assume: &["With how many."],
            late_today: Some("Once the room confirms the stage."),
            often_today: Some("Once a match."),
            show: "show-drawn",
            ..BLANK
        },
        // ------------------ a battle stage's end (decided 2026-12-16)
        Situation {
            id: "last_one_standing",
            title: "Battle: the last one standing",
            kind: "last_one_standing",
            lines: &["battle last one standing"],
            when_proposed: Some(
                "In a battle stage, when everyone else is out before the song ends, the player still in: in place of today's stage won there (decided 2026-12-16). Not at the results: the place's line says first there.",
            ),
            saw: "The last other player has just been knocked out. The song plays on, and they are alone on the field.",
            not_assume: &[
                "That the song is over: it plays on, and song finished comes at its end.",
                "That they did it themselves: the others may have failed on their own.",
                "That the match is won.",
            ],
            late_today: Some(BATTLE_LATE),
            show: "stage-last-one-standing",
            decided: true,
            ..BLANK
        },
        Situation {
            id: "end_mark",
            title: "Battle: the play's end, a mark (every shock dodged)",
            kind: "end_mark",
            lines: &["battle mark every shock dodged"],
            when_proposed: Some(
                "At a battle stage's play's end, where there is no lamp to tell (a plain Clear, or Absolute Dito, which says cleared there too): the play's highest mark, in place of cleared (decided 2026-12-16; the marks' order is open). This one: shocks were sent against the player and they stepped on none. At the end moment, as the lamp's line is in a play of one's own.",
            ),
            saw: "The last note has just been judged in a battle stage. Every shock the others sent was dodged: none stepped on. The results will show the mark beside the lamp.",
            not_assume: &[
                "How many shocks were sent: one is enough.",
                "That the play was otherwise good: a plain Clear.",
                "That the stage is won.",
                "That cleared is said too: it is said in cleared's place.",
            ],
            show: "stage-mark",
            decided: true,
            ..BLANK
        },
        Situation {
            id: "stage_first",
            title: "A stage's results: first in the stage",
            kind: "stage_first",
            lines: &["battle stage first"],
            when_proposed: Some(PLACE_DECIDED),
            saw: "The stage's grade has landed and its points come in on the Standings: the player has the stage's most, alone.",
            not_assume: &[
                "That the match is won, or that they lead it.",
                "That they outlasted anyone: the others may all have finished too.",
            ],
            show: "stage-unchanged",
            decided: true,
            ..BLANK
        },
        Situation {
            id: "stage_first_shared",
            title: "A stage's results: first in the stage, shared",
            kind: "stage_first_shared",
            lines: &["battle stage first shared"],
            when_proposed: Some(PLACE_DECIDED),
            saw: "The stage's points come in: the player has the stage's most, and so do others.",
            not_assume: &["With how many.", "That the match is drawn."],
            show: "stage-shared-first",
            decided: true,
            ..BLANK
        },
        Situation {
            id: "stage_second",
            title: "A stage's results: second in the stage",
            kind: "stage_second",
            lines: &["battle stage second"],
            when_proposed: Some(PLACE_DECIDED),
            saw: "The stage's points come in: the player has the stage's second most (alone or with others).",
            not_assume: &["How many played.", "That they lost ground in the match."],
            show: "stage-middle-up",
            decided: true,
            ..BLANK
        },
        Situation {
            id: "stage_third",
            title: "A stage's results: third in the stage",
            kind: "stage_third",
            lines: &["battle stage third"],
            when_proposed: Some(PLACE_DECIDED),
            saw: "The stage's points come in: the player has the stage's third most (alone or with others).",
            not_assume: &[
                "How many played: third may be last.",
                "That they lost ground in the match.",
            ],
            show: "stage-first-stage",
            decided: true,
            ..BLANK
        },
        Situation {
            id: "stage_placed",
            title: "A stage's results: fourth or lower in the stage",
            kind: "stage_placed",
            lines: &["battle stage placed"],
            when_proposed: Some(PLACE_DECIDED),
            saw: "The stage's points come in: the player is fourth or lower in the stage.",
            not_assume: &[
                "Which place: one line for every place from fourth.",
                "That they were knocked out.",
            ],
            show: "stage-no-lines",
            decided: true,
            ..BLANK
        },
        Situation {
            id: "standings_lead",
            title: "A stage's results: took the lead in the match",
            kind: "standings_lead",
            lines: &["battle standings lead"],
            when_proposed: Some(STANDINGS_DECIDED),
            saw: "The standings' rows slide: the player moves up into first place in the match (alone or shared).",
            not_assume: &["That the match is won: stages are left.", "By how much."],
            show: "stage-last-one-standing",
            decided: true,
            ..BLANK
        },
        Situation {
            id: "standings_up",
            title: "A stage's results: up in the match",
            kind: "standings_up",
            lines: &["battle standings up"],
            when_proposed: Some(STANDINGS_DECIDED),
            saw: "The standings' rows slide: the player moves up in the match, not to first.",
            not_assume: &["How many places.", "That they won the stage."],
            show: "stage-middle-up",
            decided: true,
            ..BLANK
        },
        Situation {
            id: "standings_down",
            title: "A stage's results: down in the match",
            kind: "standings_down",
            lines: &["battle standings down"],
            when_proposed: Some(STANDINGS_DECIDED),
            saw: "The standings' rows slide: the player moves down in the match, from first or lower.",
            not_assume: &[
                "How many places.",
                "That they played badly: others may have played better.",
            ],
            show: "stage-mark",
            decided: true,
            ..BLANK
        },
        Situation {
            id: "match_first",
            title: "A stage's results: the match won",
            kind: "match_first",
            lines: &["battle match first"],
            when_proposed: Some(MATCH_PLACE_DECIDED),
            saw: "The final stage's rows slide to the match's end: the player is first in the match, alone.",
            not_assume: &["That they won the final stage."],
            show: "stage-final",
            decided: true,
            ..BLANK
        },
        Situation {
            id: "match_first_shared",
            title: "A stage's results: the match's first place, shared",
            kind: "match_first_shared",
            lines: &["battle match first shared"],
            when_proposed: Some(MATCH_PLACE_DECIDED),
            saw: "The final stage's rows slide to the match's end: the player shares first place in the match.",
            not_assume: &["With how many."],
            show: "stage-shared-first",
            decided: true,
            ..BLANK
        },
        Situation {
            id: "match_second",
            title: "A stage's results: second in the match",
            kind: "match_second",
            lines: &["battle match second"],
            when_proposed: Some(MATCH_PLACE_DECIDED),
            saw: "The final stage's rows slide to the match's end: the player is second in the match.",
            not_assume: &["How many played.", "That they lost the final stage."],
            show: "stage-confirmed-late",
            decided: true,
            ..BLANK
        },
        Situation {
            id: "match_third",
            title: "A stage's results: third in the match",
            kind: "match_third",
            lines: &["battle match third"],
            when_proposed: Some(MATCH_PLACE_DECIDED),
            saw: "The final stage's rows slide to the match's end: the player is third in the match.",
            not_assume: &["How many played: third may be last."],
            show: "stage-reduced",
            decided: true,
            ..BLANK
        },
        Situation {
            id: "match_placed",
            title: "A stage's results: fourth or lower in the match",
            kind: "match_placed",
            lines: &["battle match placed"],
            when_proposed: Some(MATCH_PLACE_DECIDED),
            saw: "The final stage's rows slide to the match's end: the player is fourth or lower in the match.",
            not_assume: &["Which place: one line for every place from fourth."],
            show: "stage-no-lines",
            decided: true,
            ..BLANK
        },
    ]
}

/// A row of a sheet: its label and what it says.
#[derive(Clone, Debug, Serialize)]
pub struct Row {
    pub label: &'static str,
    pub items: Vec<String>,
}

/// A sheet as the page and the documents show it.
#[derive(Clone, Debug, Serialize)]
pub struct Sheet {
    pub id: &'static str,
    pub title: &'static str,
    pub kind: &'static str,
    /// play, battle, results or select.
    pub group: &'static str,
    /// today or draft.
    pub origin: &'static str,
    /// What it proposes is the maintainer's decision, not built yet.
    pub decided: bool,
    /// The game says its lines (since step 2, [`built`]).
    pub built: bool,
    /// The step of plan `announcer-revamp` since which the game says
    /// them ([`since`]; 0 where it does not).
    pub since: u8,
    pub lines: Vec<&'static str>,
    pub rows: Vec<Row>,
    /// The scenario that shows it, and the kind to select there.
    pub show: &'static str,
}

fn seconds(s: f64) -> String {
    let t = format!("{s:.2}");
    let t = t.trim_end_matches('0').trim_end_matches('.');
    format!("{t} s")
}

fn ms(s: f64) -> String {
    format!("{} ms", (s * 1000.0).round())
}

fn shape(s: Shape) -> &'static str {
    match s {
        Shape::Linear => "straight",
        Shape::EqualPower => "equal-power",
        Shape::Exponential => "exponential",
    }
}

fn sense(s: Sense) -> &'static str {
    s.name()
}

/// A class's plural, in plain words.
fn class_words(c: Class) -> &'static str {
    match c {
        Class::Opening => "opening lines",
        Class::Urgent => "urgent lines",
        Class::Outcome => "outcome lines",
        Class::Event => "event lines",
        Class::Remark => "remarks",
    }
}

fn list(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [a, b] => format!("{a} and {b}"),
        [rest @ .., last] => format!("{}, and {last}", rest.join(", ")),
    }
}

/// How a cut sounds under these rules, in words.
pub fn cut_words(rules: &Rules) -> String {
    let c = &rules.cut;
    let next = if c.next_after <= 0.0 {
        "the new line starting as the fade starts".to_string()
    } else if (c.next_after - c.fade).abs() < 1e-9 {
        "the new line starting as the fade ends".to_string()
    } else if c.next_after < c.fade {
        format!("the new line starting {} into the fade", ms(c.next_after))
    } else {
        format!(
            "the new line starting {} after the fade ends",
            ms(c.next_after - c.fade)
        )
    };
    format!(
        "a {} {} fade, {next}",
        ms(c.fade.max(ddi_voice_director::MIN_FADE)),
        shape(c.shape)
    )
}

/// Classes in words: "any line" for all of them.
fn classes_words(cs: &[Class]) -> String {
    if cs.len() == Class::ALL.len() {
        return "any line".into();
    }
    list(
        &cs.iter()
            .map(|c| class_words(*c).to_string())
            .collect::<Vec<_>>(),
    )
}

fn classes(rules: &Rules, of: Class, action: Action) -> Vec<Class> {
    Class::ALL
        .into_iter()
        .filter(|c| rules.table.get(of).get(*c) == action)
        .collect()
}

fn cut_by(rules: &Rules, kind: &Kind) -> Vec<String> {
    let mut by: Vec<String> = Class::ALL
        .into_iter()
        .filter(|c| rules.table.get(*c).get(kind.class) == Action::Cut && *c != kind.class)
        .map(|c| class_words(c).to_string())
        .collect();
    if rules.table.get(kind.class).get(kind.class) == Action::Cut {
        by.push(format!("another of the {}", class_words(kind.class)));
    } else if rules.higher_order_cuts.contains(&kind.class) {
        by.push(format!("{} of a higher order", class_words(kind.class)));
    }
    // No retort on the results: a play's mistakes are over there.
    if kind.sense == Sense::Praise
        && !kind.group.at_results()
        && rules.retort.enabled
        && rules.retort.cuts
    {
        by.push("the retort, where a mistake lands while it is said".into());
    }
    if kind.has(Tag::Milestone) && rules.choices.battle_cuts_milestones {
        by.push("a battle line, in a stage (O13)".into());
    }
    if kind.has(Tag::Intro) && rules.choices.comment_cuts_intro {
        by.push("song select's comment, as a chart is started".into());
    }
    by
}

/// The battle's lines said at a stage's results (beside the results'
/// own group).
const AT_RESULTS: &[&str] = &[
    "stage_won",
    "stage_not_won",
    "stage_drawn",
    "song_finished",
    "match_won",
    "match_not_won",
    "match_drawn",
];

/// When the results' grade lands, in words (round AV4, [`crate::reveal`]).
pub fn landing_words() -> String {
    use crate::reveal::{END_MARGIN, FAIL_HOLD, SETTLE, ddi_landings};
    let all = ddi_landings();
    let by = all
        .iter()
        .map(|(g, t)| format!("{g} {}", seconds(*t)))
        .collect::<Vec<_>>();
    let (lo, hi) = (all[0].1, all[all.len() - 1].1);
    format!(
        "the grade lands {} to {} after the results open, by the grade earned (under DDI: {}), the results opening {} after the last note's end ({} after a fail). Any press lands it at once (a key, a pad's button or a tap only from {} on; a mouse's or a finger's press at any time). Nothing is revealed, and it is told as the results open, after a fail or a quit and on a replay's results. Under reduced motion the grade lands after the same waits, its wheel drawn still (D1, decided by the maintainer on 2026-12-14, built in round RM)",
        seconds(lo),
        seconds(hi),
        list(&by),
        seconds(END_MARGIN),
        seconds(FAIL_HOLD),
        seconds(SETTLE),
    )
}

/// A results line's lateness under the reveal.
fn reveal_late(kind: &str) -> String {
    match kind {
        "quit" => {
            "Today: as the results open: a quit's results reveal nothing (no grade to climb)."
                .into()
        }
        "cheer" => format!(
            "Today: 2.5 s after the results' line starts, whatever its length (it may overlap a long line); that line is told as {}.",
            landing_words()
        ),
        k if AT_RESULTS.contains(&k) => format!(
            "Today, at a stage's results: once the room has confirmed the stage and the grade has landed, whichever comes later; {} (a stage's results reveal the grade as a play's do).",
            landing_words()
        ),
        _ => format!("Today: told as {}.", landing_words()),
    }
}

/// What a results line may come right after: the play's end line, still
/// being said where nothing is revealed or the reveal was skipped.
fn end_line_before(rules: &Rules, kind: &Kind, results: bool) -> String {
    let end = rules.kind("cleared").map_or(Class::Outcome, |k| k.class);
    let draft = match rules.table.get(kind.class).get(end) {
        Action::Cut => "cuts it",
        Action::Wait => "waits for its voice to end",
        Action::Drop => "is dropped",
    };
    if results {
        let c = &rules.choices;
        let bound = seconds(c.end_line_bound);
        let rule = match c.end_line {
            ddi_voice_director::EndLine::Queue => {
                "it waits for the end line's voice to end, however long (O17: queue)".to_string()
            }
            ddi_voice_director::EndLine::Cut => format!(
                "it waits for the end line's voice to end where at most {bound} is left, else cuts it (O17: cut)"
            ),
            ddi_voice_director::EndLine::Drop => format!(
                "it waits for the end line's voice to end where at most {bound} is left, else is dropped (O17: drop)"
            ),
        };
        use ddi_voice_director::{EndFullCombo, ResultsShape};
        let ends = match c.results_shape {
            ResultsShape::LampAtEnd => {
                "under DDI the lamp's line alone, cleared for a plain Clear and for Absolute Dito, in a battle stage the highest mark in cleared's place, or failed; today's game says the full combo's line then cleared, cleared, or failed"
            }
            ResultsShape::LampThenGrade if c.end_full_combo == EndFullCombo::LampWaits => {
                "cleared or failed; under DDI's lamp then grade, the full combo's line waits for the lamp's (O20: the lamp waits), and today's game says it before cleared"
            }
            _ => "cleared, the full combo's line then cleared, or failed",
        };
        format!(
            "The play's end line ({ends}), begun at the last note (with Song ending, at the end moment): it may still be being said where nothing is revealed (a replay, a fail's results). A press that skips the reveal fades it (D3). Today this line then plays over it; under the draft's director the two never speak at once (D2): {rule}."
        )
    } else {
        format!(
            "At a stage's results: the play's end line (cleared, the full combo's line then cleared, or failed), begun at the last note, where the grade landed early (a press) while it was still being said. Today this line waits for its end; under the draft's director it {draft}."
        )
    }
}

/// The sheets, their computed rows made from `rules` and the lines'
/// catalog.
pub fn sheets(rules: &Rules, lines: &[LineInfo]) -> Vec<Sheet> {
    situations()
        .into_iter()
        .filter_map(|s| sheet(&s, rules, lines))
        .collect()
}

/// Whether the game says a decided situation's lines: each is a line of
/// the game's catalog, ours (built in step 2 of plan `announcer-revamp`,
/// round S2b), or it has none of its own (a stage's grade says the
/// results' grade lines).
pub fn built(s: &Situation) -> bool {
    (s.decided || PROPOSED_BUILT.contains(&s.id))
        && s.lines.iter().all(|l| {
            ddi_library::announcer::Line::parse(l)
                .is_some_and(|l| l.origin() == ddi_library::announcer::Origin::Ours)
        })
}

/// The situations the game says on the draft's proposal alone, no
/// decision of the maintainer's: song select's comments from the player
/// model (step 5, round S5b) and a trouble spot gone through clean (step
/// 6, round S6b): built on the plan's recommendations under his standing
/// word of 2026-12-18, "Keep the announcer front going even if I don't
/// answer", every choice in them proposed.
pub const PROPOSED_BUILT: [&str; 6] = [
    "comment_chasing",
    "comment_favorite",
    "comment_stretch",
    "comment_comfortable",
    "spot_clean",
    "spot_clean_first",
];

/// The step of plan `announcer-revamp` since which the game says a
/// built situation's lines: the comeback's (round S3a) and the
/// retort's (round S3b) since step 3, the evaluation's remarks (round
/// S4b) since step 4, song select's comments from the player model
/// (round S5b) since step 5, the trouble spots' (round S6b) since step
/// 6, the rest since step 2.
pub fn since(s: &Situation) -> u8 {
    match s.id {
        _ if !built(s) => 0,
        "comeback" | "retort" => 3,
        "remark_rough" | "remark_even" | "remark_strong" | "remark_on_fire" => 4,
        "spot_clean" | "spot_clean_first" | "spot_ahead" => 6,
        id if PROPOSED_BUILT.contains(&id) => 5,
        _ => 2,
    }
}

fn sheet(s: &Situation, rules: &Rules, lines: &[LineInfo]) -> Option<Sheet> {
    let kind = rules.kind(s.kind)?;
    let group = match kind.group {
        ddi_voice_director::Group::Play => "play",
        ddi_voice_director::Group::Battle | ddi_voice_director::Group::StageResults => "battle",
        ddi_voice_director::Group::Results => "results",
        ddi_voice_director::Group::Select => "select",
    };
    let draft = kind.origin == Origin::Draft || s.proposed;
    let mut rows = Vec::new();
    let mut push = |label: &'static str, items: Vec<String>| {
        if !items.is_empty() {
            rows.push(Row { label, items });
        }
    };
    push(
        "Said when",
        [
            s.when_today.map(|w| format!("Today: {w}")),
            s.when_proposed.map(|w| {
                if s.decided && built(s) {
                    format!("Decided, in the game since step {}: {w}", since(s))
                } else if built(s) {
                    format!("Proposed, in the game since step {}: {w}", since(s))
                } else if s.decided {
                    format!("Decided, not in the game yet: {w}")
                } else if draft {
                    format!("Proposed, not in the game yet: {w}")
                } else {
                    format!("Proposed: {w}")
                }
            }),
        ]
        .into_iter()
        .flatten()
        .collect(),
    );
    push("What the player just did or saw", vec![s.saw.to_string()]);
    push(
        "It may not assume",
        s.not_assume.iter().map(|n| n.to_string()).collect(),
    );
    // How late.
    let stage_results = kind.group == ddi_voice_director::Group::StageResults;
    let at_results = group == "results" || AT_RESULTS.contains(&s.kind) || stage_results;
    let mut late = Vec::new();
    // The results' own lines: when the reveal lets them be said, as the
    // game times it (round AV4); the battle's said at a stage's results
    // too: their own words, then that.
    if stage_results {
        late.push(format!(
            "Decided: the stage's reorder begins once its grade has landed and the room has confirmed the stage (an online stage whose others still play: once the room confirms it); {}. A press, or reduced motion, puts the reorder at its end at once: the stage's lines due then are raised at that instant.",
            landing_words()
        ));
    } else if group == "results" && s.proposed {
        let how = if s.decided { "Decided" } else { "Proposed" };
        late.push(format!("{how}: told as {}.", landing_words()));
    } else if group == "results" {
        late.push(reveal_late(s.kind));
    } else if let Some(t) = s.late_today {
        late.push(format!("Today: {t}"));
    }
    if at_results && group != "results" && !stage_results {
        late.push(reveal_late(s.kind));
    }
    let waits = classes(rules, kind.class, Action::Wait);
    let drops = classes(rules, kind.class, Action::Drop);
    late.push(format!(
        "Under the draft's director: at once where the voice is free{}{}.",
        if waits.is_empty() {
            String::new()
        } else {
            format!(
                "; behind {} it waits for that line's voice to end, {}",
                classes_words(&waits),
                match kind.worth {
                    _ if kind.has(Tag::Ahead) => "so long as its own voice can still end before the spot's first note, then it is dropped".to_string(),
                    Some(w) => format!(
                        "up to {} after it is raised, then it is dropped",
                        seconds(w)
                    ),
                    None => "as long as it takes".into(),
                }
            )
        },
        if drops.is_empty() {
            String::new()
        } else {
            format!("; behind {} it is dropped", classes_words(&drops))
        }
    ));
    if group == "results" || stage_results {
        late.push(format!(
            "A press that lands the grade early (D3): {}; with Settings opened over the results it is not said (D4).",
            match rules.choices.after_skip {
                ddi_voice_director::AfterSkip::All => "it is said as at a landing by itself (O18: all)",
                ddi_voice_director::AfterSkip::First => "it is said only if it is the landing's first line (O18: first)",
                ddi_voice_director::AfterSkip::Nothing => "it is not said (O18: nothing)",
            }
        ));
    }
    push("How late it can be heard", late);
    // Before.
    let mut before: Vec<String> = s.before.map(str::to_string).into_iter().collect();
    let cuts = classes(rules, kind.class, Action::Cut);
    if !waits.is_empty() && !kind.has(Tag::Retort) {
        before.push(if waits.len() == Class::ALL.len() {
            "The end of any line it waited behind.".to_string()
        } else {
            format!(
                "The end of one of the {} it waited behind.",
                classes_words(&waits)
            )
        });
    }
    if !cuts.is_empty() {
        before.push(format!(
            "One of the {} cut short by it.",
            classes_words(&cuts)
        ));
    }
    if stage_results {
        before.push("The stage's line before it in the queue: the grade's line, then the place's. Each waits for the one before it to end.".into());
        before.push(end_line_before(rules, kind, true));
    } else if at_results && s.kind != "cheer" {
        before.push(end_line_before(rules, kind, group == "results"));
    }
    push("What may be heard just before it", before);
    // Cuts.
    let cut = cut_words(rules);
    let mut cuts_row = Vec::new();
    if s.when_today.is_some() {
        cuts_row.push(
            "Today nothing is cut: a line due while another speaks plays over it, or is dropped; a quit or a restart stops every sound (5 ms fade on desktop, none on the web).".into(),
        );
    }
    if !cuts.is_empty() {
        cuts_row.push(format!(
            "It cuts {} being said ({cut}).",
            classes_words(&cuts)
        ));
    }
    if kind.has(Tag::Retort) {
        cuts_row.push(if rules.retort.cuts {
            format!("It cuts the praise line it answers ({cut}; O4).")
        } else {
            "It follows the praise line it answers, at its voiced end (O4).".into()
        });
    }
    if kind.has(Tag::Comment) && rules.choices.comment_cuts_intro {
        cuts_row.push(format!("It cuts song select's intro ({cut})."));
    }
    let by = cut_by(rules, kind);
    let stop = format!(
        "a {} {} fade",
        ms(rules.stop.fade.max(ddi_voice_director::MIN_FADE)),
        shape(rules.stop.shape)
    );
    cuts_row.push(if by.is_empty() {
        format!("Under the draft's director it is cut only by a quit or a restart ({stop}).")
    } else {
        format!(
            "Under the draft's director it may be cut by {} ({cut}), and by a quit or a restart ({stop}). Its text should make sense cut short.",
            list(&by)
        )
    });
    push("What it cuts, and what cuts it", cuts_row);
    // How often.
    let mut often = Vec::new();
    if let Some(t) = s.often_today {
        often.push(format!("Today: {t}"));
    }
    if let Some(f) = &kind.family
        && let Some(c) = rules.cooldowns.get(f)
    {
        often.push(format!(
            "Under the draft's director: once said, no other line of its family ({f}) for {}.",
            seconds(*c)
        ));
    }
    if kind.has(Tag::Spaced) {
        let p = &rules.spacing;
        often.push(if kind.has(Tag::Failing) {
            format!(
                "Under the director's spacing (round S2d, proposed): not before {} of notes and either {} notes or {} of notes; {} after the last line's voice; {} after the last remark where that was danger too.",
                seconds(p.danger.start.seconds),
                p.danger.start.notes,
                seconds(p.danger.start.or_seconds),
                seconds(p.danger.after_line),
                seconds(p.between)
            )
        } else {
            format!(
                "Under the director's spacing (round S2d, proposed): not before {} of notes and either {} notes or {} of notes; {} after the last line's voice; {} after the last remark's start ({} where its state was another); its voice ending {} before a milestone or the play's end line expected.",
                seconds(p.start.seconds),
                p.start.notes,
                seconds(p.start.or_seconds),
                seconds(p.after_line),
                seconds(p.between),
                seconds(p.between_changed),
                seconds(p.ahead)
            )
        });
    }
    if kind.has(Tag::OnceAStretch) {
        often.push(
            "Once a stretch of its form (2.14 item 28, decided 2026-12-18): from the form settling in it until it settles in another band; raised again in the same stretch, it is not said. One raised and not said (held, then its place taken; behind another line) leaves the stretch as it was.".into(),
        );
    }
    if kind.has(Tag::Retort) {
        let r = &rules.retort;
        often.push(format!(
            "At most {} a play, at least {} apart, never in a play's first {}.",
            r.per_play,
            seconds(r.cooldown),
            seconds(r.not_before)
        ));
    }
    push("How often", often);
    // Where.
    let told: Vec<String> = Place::ALL
        .into_iter()
        .filter(|p| rules.told_in(kind, *p))
        .map(|p| p.name().to_string())
        .collect();
    push(
        "Where",
        vec![if told.is_empty() {
            "Nowhere under these rules.".into()
        } else {
            format!("Told in {}.", list(&told))
        }],
    );
    push(
        "Class and sense",
        vec![format!(
            "{}{}, {}.",
            kind.class.name(),
            if kind.order > 0 && kind.order < 255 {
                format!(" (order {})", kind.order)
            } else {
                String::new()
            },
            sense(kind.sense)
        )],
    );
    // Fallback.
    let mut fb = Vec::new();
    // Since 2026-12-16 the lamp's chain ends in cleared itself: silence
    // only where the pack lacks that too.
    let last = "silence";
    for id in s.lines {
        let f = lines
            .iter()
            .find(|l| l.id == *id)
            .map(|l| l.fallbacks.clone())
            .unwrap_or_default();
        let ours_at_select = id.starts_with("select music comment ")
            && ddi_library::announcer::Line::parse(id)
                .is_some_and(|l| l.origin() == ddi_library::announcer::Origin::Ours);
        fb.push(if ours_at_select {
            // Asked with the chart's own (`ddi_library::announcer::Asked`).
            format!(
                "{id}: the comment StepMania's rule gives the chart (repeat, new, hard or general; the study, which has no chart, says {}), then {last}.",
                f.join(", then ")
            )
        } else if f.is_empty() {
            format!("{id}: nothing in its place; {last}.")
        } else {
            format!("{id}: {}, then {last}.", f.join(", then "))
        });
    }
    // A long list of one fallback each reads as one sentence.
    if fb.len() > 4 {
        let first = fb[0].split_once(": ").map(|(_, f)| f.to_string());
        if fb
            .iter()
            .all(|l| l.split_once(": ").map(|(_, f)| f.to_string()) == first)
        {
            fb = vec![format!("Each: {}", first.unwrap_or_default())];
        }
    }
    push("If a pack lacks it", fb);
    Some(Sheet {
        id: s.id,
        title: s.title,
        kind: s.kind,
        group,
        origin: if draft { "draft" } else { "today" },
        decided: s.decided && !built(s),
        built: built(s),
        since: since(s),
        lines: s.lines.to_vec(),
        rows,
        show: s.show,
    })
}

fn wrap(text: &str, width: usize, first: &str, rest: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut line = first.to_string();
    let mut empty = true;
    for word in text.split_whitespace() {
        if !empty && line.chars().count() + 1 + word.chars().count() > width {
            out.push(line);
            line = rest.to_string();
            empty = true;
        }
        if !empty {
            line.push(' ');
        }
        line.push_str(word);
        empty = false;
    }
    out.push(line);
    out
}

/// A sheet as Markdown, for the revamp document.
pub fn markdown(s: &Sheet, texts: &[String]) -> String {
    let mut out = format!("#### {}\n\n", s.title);
    let lines: Vec<String> = s.lines.iter().map(|l| format!("`{l}`")).collect();
    out.push_str(&wrap(&format!("Line: {}.", list(&lines)), 72, "", "").join("\n"));
    out.push_str("\n\n");
    for row in &s.rows {
        if row.items.len() == 1 {
            out.push_str(
                &wrap(&format!("**{}**: {}", row.label, row.items[0]), 72, "", "").join("\n"),
            );
            out.push('\n');
        } else {
            out.push_str(&format!("**{}**:\n\n", row.label));
            for item in &row.items {
                out.push_str(&wrap(item, 72, "- ", "  ").join("\n"));
                out.push('\n');
            }
        }
        out.push('\n');
    }
    if !texts.is_empty() {
        if s.built {
            out.push_str(&format!(
                "**Texts** (Mr. Clank, English, in the game since step {}, to be rewritten):\n\n",
                s.since
            ));
        } else {
            out.push_str("**Provisional texts** (Mr. Clank, English, to be rewritten):\n\n");
        }
        for t in texts {
            out.push_str(&format!("- \"{t}\"\n"));
        }
        out.push('\n');
    }
    out.push_str(
        &wrap(
            &format!("**Show me**: the study's scenario `{}`.", s.show),
            72,
            "",
            "",
        )
        .join("\n"),
    );
    out.push('\n');
    out
}

/// A sheet as the comment above its line in `pack.toml`.
pub fn pack_comment(s: &Sheet) -> String {
    let mut out = vec![if s.built {
        format!(
            "# {}: texts in the game since step {}, to be rewritten.",
            s.title, s.since
        )
    } else {
        format!("# {}: PROVISIONAL texts, to be rewritten.", s.title)
    }];
    for row in &s.rows {
        if let [one] = row.items.as_slice() {
            out.extend(wrap(&format!("{}: {one}", row.label), 76, "# ", "#   "));
        } else {
            out.push(format!("# {}:", row.label));
            for item in &row.items {
                out.extend(wrap(item, 76, "# - ", "#   "));
            }
        }
    }
    out.push(format!("# Show me: the study's scenario {}.", s.show));
    out.join("\n")
}
