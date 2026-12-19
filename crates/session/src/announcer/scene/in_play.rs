//! The announcer studio's scenes in play (plan `announcer-studio`,
//! step 4): for each line said during a play, a bundled chart played as
//! a staged play ([`Staging`]: from a few seconds before the moment, what
//! came before given, chosen notes missed or pressed off), so that the
//! line is said by the real announcer over the real play, the rest of
//! what it says with it.
//!
//! - [`pick`]: the chart and what of the settings the scene changes (a
//!   battery gauge, failing at once, DDR A's rules), before it loads.
//! - [`stage`]: the play once the chart is loaded, under the rules and
//!   options it is played with.

use std::collections::HashMap;

use ddi_chart::{Difficulty, Song};
use ddi_engine::autoplay;
use ddi_engine::player::{PlayOptions, Player};
use ddi_engine::rules::{FailType, Judgement, LifeType, Ruleset, presets};
use ddi_library::announcer::Line;
use ddi_library::manifest::ManifestEntry;
use ddi_ui::Mark;
use ddi_ui::screens::stage::Caption;
use ddi_ui::state::settings::Settings;

use crate::announcer::GO_BEFORE;
use crate::announcer::moments::COMBO_BROKEN_AT;
use crate::play::START_LOOKAHEAD;
use crate::play::staging::{self, Staging, Touch};

/// Seconds a scene goes on after its line is due.
const TAIL: f64 = 1.5;
/// Seconds of play before a scene's moment: it opens in the play, with
/// time to see what is going on.
const LEAD: f64 = 4.0;
/// The length of a line's sound where it is not known, seconds.
const UNKNOWN: f64 = 1.5;
/// Seconds here we go's scene leaves before it: room for a first frame
/// drawn late, none for a ready.
const GO_SPARE: f64 = 0.4;

/// The chart a play line's scene is on, and what it plays it with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pick {
    /// A bundled song, and its chart of this difficulty in Single.
    pub song: &'static str,
    pub difficulty: Difficulty,
    /// StepMania's battery with this many lives (the oni comment, a life
    /// lost, the last life).
    pub battery: Option<u8>,
    /// The life running out fails the play at once (danger's scene, the
    /// fail's).
    pub fail_at_once: bool,
    /// The rules played by (`ddr-a`: a plain full combo is DDR A's);
    /// `None`: the player's.
    pub ruleset: Option<&'static str>,
}

impl Pick {
    /// The settings its play is played with, from the player's: their
    /// rules where they are StepMania's (ITG where they are another
    /// game's; the pick's own where it has one), the gauge it wants.
    pub fn settings(&self, settings: &Settings) -> Settings {
        let mut s = settings.clone();
        if presets::by_id(&s.ruleset).is_none_or(|r| !r.is_stepmania() || r.is_ffr()) {
            s.ruleset = "itg".into();
        }
        if let Some(id) = self.ruleset {
            s.ruleset = id.into();
        }
        s.stepmania.life_type = match self.battery {
            Some(lives) => {
                s.stepmania.lives = lives;
                LifeType::Battery
            }
            None => LifeType::Bar,
        };
        if self.fail_at_once {
            s.stepmania.fail = FailType::Immediate;
        }
        s
    }
}

/// The style the scenes are played in.
pub const STYLE: &str = "dance-single";

/// The index of `pick`'s chart among `songs`, where it is there.
pub fn chart_index(pick: &Pick, songs: &[ManifestEntry]) -> Option<usize> {
    let song = songs.iter().find(|e| e.id == pick.song)?;
    song.charts
        .iter()
        .find(|c| c.layout == STYLE && c.difficulty == pick.difficulty.name())
        .map(|c| c.index)
}

/// Each scene's song: Beatucada's Medium, 217 steps from 7.9 s.
const SONG: (&str, Difficulty) = ("beatucada", Difficulty::Medium);

/// The scene of play line `line` (`None`: not one said in play).
pub fn pick(line: Line) -> Option<Pick> {
    let mut p = Pick {
        song: SONG.0,
        difficulty: SONG.1,
        battery: None,
        fail_at_once: false,
        ruleset: None,
    };
    match line {
        Line::Ready
        | Line::HereWeGo
        | Line::Restart
        | Line::CommentHot
        | Line::CommentGood
        | Line::Combo(_)
        | Line::ComboOverflow
        | Line::ComboStopped
        | Line::Retort
        | Line::SpotClean
        | Line::SpotCleanFirst
        | Line::SpotAhead
        | Line::FullComboW(_)
        | Line::Cleared => {}
        Line::CommentOni | Line::LifeLost | Line::LastLife => p.battery = Some(4),
        Line::FullCombo => p.ruleset = Some("ddr-a"),
        // The evaluation's remarks are DDI's alone (step 4, round S4b).
        Line::Remark(_) => p.ruleset = Some(ddi_engine::rules::ddi::ID),
        // A play that can fail: in danger, and failed at once; back from
        // a near fail.
        Line::CommentDanger | Line::Failed | Line::Comeback => p.fail_at_once = true,
        _ => return None,
    }
    Some(p)
}

/// A play line's scene, staged.
#[derive(Clone, Debug, PartialEq)]
pub struct PlayScene {
    pub staging: Staging,
    /// The play again after the restart (the restart's scene).
    pub restarted: Option<Staging>,
    pub caption: Caption,
    /// It plays on to the end and into the results.
    pub results: bool,
}

/// The judged steps' seconds (taps, holds' and rolls' heads, lifts), in
/// order, and the song second at which each makes the combo go up (one
/// a step, or a row under per-row combo).
struct Steps {
    at: Vec<f64>,
    combos: Vec<f64>,
}

impl Steps {
    fn of(player: &Player) -> Steps {
        let mut at: Vec<f64> = player
            .judge()
            .notes()
            .iter()
            .filter(|n| n.judgeable && n.note.kind.is_tap_like())
            .map(|n| n.seconds)
            .collect();
        at.sort_by(f64::total_cmp);
        let mut combos = at.clone();
        if player.ruleset().combo.per_row {
            combos.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
        }
        Steps { at, combos }
    }

    /// The first step at or after `t`.
    fn after(&self, t: f64) -> Option<f64> {
        self.at.iter().copied().find(|&s| s >= t)
    }

    /// The first step at or after `t` alone at its second (no jump: one
    /// miss there costs one life).
    fn lone_after(&self, t: f64) -> Option<f64> {
        self.at
            .iter()
            .copied()
            .find(|&s| s >= t && self.at.iter().filter(|&&o| (o - s).abs() < 1e-6).count() == 1)
    }

    /// The combo's rises in `from..to`.
    fn rises(&self, from: f64, to: f64) -> u32 {
        self.combos.iter().filter(|&&s| s >= from && s < to).count() as u32
    }
}

/// Song second `at` minus `lead`, a little before a step, never before
/// the song.
fn before(at: f64, lead: f64) -> f64 {
    (at - lead).max(0.0)
}

/// What a simulated play is at a moment.
struct At {
    life: f32,
    danger: bool,
    failed: bool,
}

/// A play of `song`'s chart `chart` under `rules` and `options`, staged
/// as `s` and played on to `until`: its life then, in danger or not,
/// failed or not.
fn simulate(
    song: &Song,
    chart: usize,
    rules: &Ruleset,
    options: PlayOptions,
    s: &Staging,
    until: f64,
) -> At {
    let mut p = Player::new(song, chart, rules.fresh(), options);
    let presses = staging::touched(autoplay::script(p.judge().notes(), 0.0), &s.touches);
    let mut edges = autoplay::edges(presses);
    autoplay::sort_edges(&mut edges);
    p.start_staged(0.0, s.from, &edges, s.combo);
    for &(t, lane, pressed) in edges.iter().filter(|e| e.0 >= s.from && e.0 < until) {
        p.update_at(t);
        p.input_at(lane, pressed, t);
    }
    p.update_at(until);
    At {
        life: p.ruleset().gauge.life(),
        danger: p.ruleset().gauge.danger(),
        failed: p.failed(),
    }
}

/// When a play of `song`'s chart `chart` under `rules` and `options`,
/// staged as `s`, comes back from a near fail (round S3a, O12), the
/// announcer's watch fed the life a frame at a time as a play feeds it;
/// `None` where it fails first, or does not come near failing in its
/// first 20 s.
fn comeback_at(
    song: &Song,
    chart: usize,
    rules: &Ruleset,
    options: PlayOptions,
    s: &Staging,
) -> Option<f64> {
    let mut p = Player::new(song, chart, rules.fresh(), options);
    let presses = staging::touched(autoplay::script(p.judge().notes(), 0.0), &s.touches);
    let mut edges = autoplay::edges(presses);
    autoplay::sort_edges(&mut edges);
    p.start_staged(0.0, s.from, &edges, s.combo);
    let mut watch = crate::announcer::comeback_watch(&p, s.from);
    let end = p.song_end_time();
    let mut next = edges.partition_point(|e| e.0 < s.from);
    let mut t = s.from;
    while watch.on() && t < end {
        while let Some(&(at, lane, pressed)) = edges.get(next).filter(|e| e.0 < t) {
            p.update_at(at);
            p.input_at(lane, pressed, at);
            next += 1;
        }
        p.update_at(t);
        if p.failed() {
            return None;
        }
        let life = f64::from(p.ruleset().gauge.life());
        if let Some(&at) = watch.life(t, life).first() {
            return Some(at);
        }
        if watch.found().near_fails.is_empty() && t > s.from + 20.0 {
            return None;
        }
        t += 1.0 / 60.0;
    }
    None
}

/// Whether scene `line` comes through the pre-start screen, as the lines
/// that open a play do. The others are said long after it has gone: their
/// scenes open in the play.
pub fn opens_on_prompt(line: Line) -> bool {
    matches!(line, Line::Ready | Line::HereWeGo)
}

/// What play line `line` is said for, ringed in its scene (`None`: not
/// one said in play): the gauge for what is said of the life, the combo
/// for what is said of it (a broken one vanishes inside the ring), the
/// receptors for the play's opening and for the evaluation's remarks (how
/// the steps are hit there).
pub fn mark(line: Line) -> Option<Mark> {
    Some(match line {
        Line::Ready
        | Line::HereWeGo
        | Line::Restart
        | Line::Remark(_)
        | Line::SpotClean
        | Line::SpotCleanFirst
        | Line::SpotAhead => Mark::Receptors,
        Line::CommentHot
        | Line::CommentGood
        | Line::CommentDanger
        | Line::CommentOni
        | Line::LifeLost
        | Line::LastLife
        | Line::Comeback
        | Line::Cleared
        | Line::Failed => Mark::Life,
        Line::Combo(_)
        | Line::ComboOverflow
        | Line::ComboStopped
        | Line::Retort
        | Line::FullComboW(_)
        | Line::FullCombo
        | Line::Lamp(_) => Mark::Combo,
        _ => return None,
    })
}

/// The results of a scene at a play's end show this long before the
/// studio again, seconds (their line and its cheer said).
pub const RESULTS_SECONDS: f64 = 6.5;

/// The scene of play line `line` on `song`'s chart `chart`, played under
/// `rules` and `options` ([`stage`], `lengths` each line's sound's
/// length), and how long it lasts from its play's start, seconds: to its
/// end, and its results' (the frame's bar).
pub fn staged(
    line: Line,
    song: &Song,
    chart: usize,
    rules: &Ruleset,
    options: PlayOptions,
    lengths: &HashMap<Line, f64>,
) -> (Option<PlayScene>, f64) {
    let length = |l: Line| l.chain().iter().find_map(|c| lengths.get(c).copied());
    let Some(scene) = stage(line, song, chart, rules, options, &length) else {
        return (None, 0.0);
    };
    // A play's stretch, to its restart or end.
    let stretch = |s: &Staging| {
        let end = s
            .restart
            .or(s.until)
            .unwrap_or_else(|| Player::new(song, chart, rules.fresh(), options).song_end_time());
        (end - s.from).max(0.0)
    };
    let played = stretch(&scene.staging) + scene.restarted.as_ref().map_or(0.0, stretch);
    let results = if scene.results { RESULTS_SECONDS } else { 0.0 };
    let seconds = played / options.clock.rate.max(0.1) + results;
    (Some(scene), seconds)
}

/// The scene of play line `line` on `song`'s chart `chart` (its
/// [`pick`]'s), played under `rules` and `options` (as the play will
/// be), `length` saying how long each line's sound is (its next one's,
/// where the voice has it). `None`: no play gives the line on it.
pub fn stage(
    line: Line,
    song: &Song,
    chart: usize,
    rules: &Ruleset,
    options: PlayOptions,
    length: &dyn Fn(Line) -> Option<f64>,
) -> Option<PlayScene> {
    let probe = Player::new(song, chart, rules.fresh(), options);
    let steps = Steps::of(&probe);
    let first = *steps.at.first()?;
    let last = *steps.at.last()?;
    let len = |l: Line| length(l).unwrap_or(UNKNOWN);
    let mid = steps.at[steps.at.len() * 2 / 5];
    let scene = |staging: Staging, caption: Caption| PlayScene {
        staging,
        restarted: None,
        caption,
        results: false,
    };
    // A play from the song's start, as the announcer opens it: ready
    // and here we go fitting before the first note, with a moment
    // before them.
    let opening = before(
        first,
        GO_BEFORE + len(Line::HereWeGo) + len(Line::Ready) + 1.0,
    );
    let mut played =
        match line {
            Line::Ready => scene(
                Staging {
                    from: opening,
                    until: Some(first + TAIL),
                    ..Staging::default()
                },
                Caption::PlayBegins,
            ),
            // No room for ready before here we go: the play opens its
            // lookahead before its start, here we go then fitting with a
            // little to spare (a first frame drawn late takes some), not
            // enough for a ready.
            Line::HereWeGo => scene(
                Staging {
                    from: before(
                        first,
                        (GO_BEFORE + len(Line::HereWeGo) + GO_SPARE - START_LOOKAHEAD).max(0.05),
                    ),
                    until: Some(first + TAIL),
                    ..Staging::default()
                },
                Caption::FirstNote,
            ),
            // In the play already, then R twice: the song again from its
            // start, opened by the restart's line.
            Line::Restart => {
                let from = before(steps.after(first + 4.0)?, 0.4);
                PlayScene {
                    staging: Staging {
                        from,
                        restart: Some(from + LEAD),
                        ..Staging::default()
                    },
                    restarted: Some(Staging {
                        from: opening,
                        until: Some(first + TAIL),
                        ..Staging::default()
                    }),
                    caption: Caption::Restart,
                    results: false,
                }
            }
            // The periodic comment, due a moment after the start.
            Line::CommentHot | Line::CommentGood | Line::CommentDanger | Line::CommentOni => {
                let from = before(mid, 0.4);
                let due = from + LEAD;
                let mut s = Staging {
                    from,
                    remarks: Some(due),
                    until: Some(due + len(line) + TAIL),
                    ..Staging::default()
                };
                let caption =
                    match line {
                        Line::CommentHot => {
                            // Where a play kept full is at full life (a gauge
                            // filling slowly is not, early on).
                            s = steps.at.iter().filter(|&&t| t >= mid).step_by(8).find_map(
                                |&t| {
                                    let from = before(t, 0.4);
                                    let due = from + LEAD;
                                    let s = Staging {
                                        from,
                                        remarks: Some(due),
                                        until: Some(due + len(line) + TAIL),
                                        ..s.clone()
                                    };
                                    let at = simulate(song, chart, rules, options, &s, due);
                                    (at.life >= 1.0).then_some(s)
                                },
                            )?;
                            Caption::FullLife
                        }
                        Line::CommentGood => {
                            // Steps missed just before: the life not full again
                            // by the comment.
                            s.touches = vec![Touch::miss(from - 1.0, from)];
                            Caption::BelowFull
                        }
                        Line::CommentDanger => {
                            // Missed for long enough before the start that the
                            // life is in danger at the comment, not run out (or
                            // back out of danger), a step at a time: that is a
                            // narrow window, with the lead's notes pressed.
                            let found = (5..=120).map(|k| f64::from(k) * 0.1).find_map(|x| {
                                let t = Staging {
                                    touches: vec![Touch::miss(from - x, from)],
                                    ..s.clone()
                                };
                                let at = simulate(song, chart, rules, options, &t, due + 0.2);
                                (at.danger && !at.failed).then_some(t)
                            })?;
                            s = found;
                            Caption::Danger
                        }
                        _ => Caption::Battery,
                    };
                scene(s, caption)
            }
            // The evaluation's remark (step 4, round S4b): every step from
            // a second before the start pressed as the form has it (On
            // fire on time, Strong every fourth step a little off, Even
            // every one, Rough further off), the remarks opening once
            // four bars have ended after the start (the evaluation reads
            // the steps played, not those judged at once before it: its
            // form after two bars, the last ones agreeing).
            Line::Remark(r) => {
                use ddi_library::announcer::Remark;
                let from = before(mid, 0.4);
                let bar = |t: f64| crate::announcer::evaluation::bar_at(&probe, t);
                let opens = bar(from) + 4;
                let mut due = from + LEAD;
                while bar(due) < opens {
                    due += 0.05;
                    if due > last {
                        return None;
                    }
                }
                let played = from - 1.0;
                let mut touches = match r {
                    Remark::OnFire => Vec::new(),
                    Remark::Strong => steps
                        .at
                        .iter()
                        .filter(|&&t| t >= played)
                        .step_by(4)
                        .map(|&t| Touch::off(t - 0.005, t + 0.005, 0.03))
                        .collect(),
                    Remark::Even => vec![Touch::off(played, f64::MAX, 0.03)],
                    Remark::Rough => vec![Touch::off(played, f64::MAX, 0.1)],
                };
                // The combo from none at the start (the step before it
                // missed, judged at once): no milestone said over the
                // scene.
                if let Some(last) = steps.at.iter().copied().rfind(|&t| t < played) {
                    touches.insert(0, Touch::miss(last - 0.01, last + 0.01));
                }
                scene(
                    Staging {
                        from,
                        touches,
                        remarks: Some(due),
                        until: Some(due + len(line) + TAIL),
                        ..Staging::default()
                    },
                    Caption::Remark(r),
                )
            }
            // The combo reaching its count a few steps after the start
            // (a count smaller than those steps: from none, sooner).
            Line::Combo(_) | Line::ComboOverflow => {
                let n = match line {
                    Line::Combo(n) => n,
                    _ => 1100,
                };
                let from = before(steps.after(first + 4.0)?, 0.4);
                let rises = steps.rises(from, from + LEAD).max(1).min(n);
                let at = steps
                    .combos
                    .iter()
                    .copied()
                    .filter(|&s| s >= from)
                    .nth(rises as usize - 1)?;
                // The steps before would make more: the last of them
                // missed.
                let mut touches = Vec::new();
                if steps.rises(0.0, from) > n - rises
                    && let Some(last) = steps.combos.iter().copied().rfind(|&s| s < from)
                {
                    touches.push(Touch::miss(last - 0.01, last + 0.01));
                }
                scene(
                    Staging {
                        from,
                        touches,
                        combo: n - rises,
                        until: Some(at + len(line) + TAIL),
                        ..Staging::default()
                    },
                    Caption::Combo {
                        count: n,
                        past: ddi_library::announcer::past_1000(n),
                    },
                )
            }
            // A combo of 60 broken by a step missed a while after the start.
            Line::ComboStopped => {
                let from = before(mid, 0.4);
                let missed = steps.lone_after(from + LEAD)?;
                scene(
                    Staging {
                        from,
                        combo: COMBO_BROKEN_AT + 10,
                        touches: vec![Touch::miss(missed - 0.01, missed + 0.01)],
                        until: Some(missed + len(line) + TAIL),
                        ..Staging::default()
                    },
                    Caption::ComboBroken,
                )
            }
            // The retort (C6, round S3b): the combo reaching 100 once the
            // play's first seconds without one are over, the step after
            // it missed while the milestone is said.
            Line::Retort => {
                let n = 100;
                let wait = crate::announcer::rules().retort.not_before + 1.0;
                let from = before(steps.after(first + 4.0)?, 0.4);
                let rises = (steps.rises(from, from + wait) + 1).min(n);
                let at = steps
                    .combos
                    .iter()
                    .copied()
                    .filter(|&s| s >= from)
                    .nth(rises as usize - 1)?;
                let missed = steps.lone_after(at + 0.05)?;
                // Missed inside the milestone's voice.
                if missed - at > len(Line::Combo(n)) {
                    return None;
                }
                let mut touches = vec![Touch::miss(missed - 0.01, missed + 0.01)];
                // The steps before would make more: the last of them
                // missed.
                if steps.rises(0.0, from) > n - rises
                    && let Some(last) = steps.combos.iter().copied().rfind(|&s| s < from)
                {
                    touches.push(Touch::miss(last - 0.01, last + 0.01));
                }
                scene(
                    Staging {
                        from,
                        touches,
                        combo: n - rises,
                        until: Some(missed + len(line) + TAIL),
                        ..Staging::default()
                    },
                    Caption::Retort,
                )
            }
            // A trouble spot (round S6b, C3), staged as the outlook hands
            // one: two four-beat parts from a step a while after the
            // start, played through clean (its line due as its last step
            // can no longer be missed); spot ahead's, from a moment before
            // it is raised to the spot's first step.
            Line::SpotClean | Line::SpotCleanFirst | Line::SpotAhead => {
                use ddi_ui::state::history::spots::{Span, Trouble};
                // The spot's first step this long after the scene's
                // middle, spot ahead's scene a second more before it: as
                // far ahead as spot ahead was raised before round S9B,
                // room enough for it now (its voice ends at most
                // `spots::AIM_MOST` before the step).
                const SPOT_AFTER: f64 = 4.0;
                let from = before(mid, 0.4);
                let first_step = steps.after(from + LEAD + SPOT_AFTER)?;
                let note = probe
                    .judge()
                    .notes()
                    .iter()
                    .find(|n| n.judgeable && (n.seconds - first_step).abs() < 1e-6)?;
                let tick = note.note.tick;
                let to = ddi_chart::Tick(tick.0 + 8 * 48);
                let spot = Trouble {
                    floor: Judgement::W5,
                    spans: [
                        Some(Span {
                            from: tick,
                            first_note: tick,
                            to,
                            first_time: line == Line::SpotCleanFirst,
                        }),
                        None,
                        None,
                    ],
                };
                let ahead = line == Line::SpotAhead;
                let staging = if ahead {
                    Staging {
                        from: before(first_step, SPOT_AFTER + 1.0),
                        until: Some(first_step + TAIL),
                        spots: Some(spot),
                        ..Staging::default()
                    }
                } else {
                    let end = probe.timing().seconds_at(to) + probe.ruleset().judge.miss_after();
                    // From a moment before the spot: the scene is its
                    // eight beats long already.
                    Staging {
                        from: before(first_step, 2.0),
                        until: Some(end + len(line) + TAIL),
                        spots: Some(spot),
                        ..Staging::default()
                    }
                };
                scene(
                    staging,
                    Caption::Spot {
                        first: line == Line::SpotCleanFirst,
                        ahead,
                    },
                )
            }
            // A battery's life lost by a step missed a while after the
            // start; the last one, two lost before it.
            Line::LifeLost | Line::LastLife => {
                let from = before(mid, 0.4);
                let missed = steps.lone_after(from + LEAD)?;
                let mut touches = vec![Touch::miss(missed - 0.01, missed + 0.01)];
                if line == Line::LastLife {
                    for back in [6.0, 4.0] {
                        let s = steps.lone_after(from - back)?;
                        touches.push(Touch::miss(s - 0.01, s + 0.01));
                    }
                }
                scene(
                    Staging {
                        from,
                        touches,
                        until: Some(missed + len(line) + TAIL),
                        ..Staging::default()
                    },
                    if line == Line::LastLife {
                        Caption::LastLife
                    } else {
                        Caption::LifeLost
                    },
                )
            }
            // Back from a near fail (O12): every step missed from a while
            // before the start (and a little after it) brings the life
            // near empty, where it stays as the gauge holds back after
            // misses; every step pressed then brings it back over half,
            // held there until the rule raises the comeback.
            Line::Comeback => {
                let from = before(mid, 0.4);
                let found = (1..=24).find_map(|k| {
                    let x = f64::from(k) * 0.5;
                    [0.0, 1.0, 2.0].into_iter().find_map(|y| {
                        let s = Staging {
                            from,
                            touches: vec![Touch::miss(from - x, from + y)],
                            ..Staging::default()
                        };
                        let at = comeback_at(song, chart, rules, options, &s)?;
                        Some(Staging {
                            until: Some(at + len(line) + TAIL),
                            ..s
                        })
                    })
                })?;
                scene(found, Caption::Comeback)
            }
            // The last steps, every step pressed into the full combo's
            // window (or a step missed before, for a clear alone); on into the
            // results.
            Line::FullComboW(_) | Line::FullCombo | Line::Cleared => {
                let from = before(last, LEAD + 1.0);
                let tier = match line {
                    Line::FullComboW(n) => Some(n.clamp(1, 3)),
                    Line::FullCombo => Some(4),
                    _ => None,
                };
                let mut touches = Vec::new();
                let caption = match tier {
                    Some(n) => {
                        let j = Judgement::ALL[usize::from(n) - 1];
                        if j > rules.combo.continue_min {
                            return None;
                        }
                        if n > 1 {
                            // Inside the tier's window, past the one before.
                            let window =
                                |j: Judgement| rules.judge.window(j).map(|w| w.early.min(w.late));
                            let inner = window(Judgement::ALL[usize::from(n) - 2])?;
                            let outer = window(j)?;
                            touches.push(Touch::off(f64::MIN, f64::MAX, (inner + outer) / 2.0));
                        }
                        let judgment = rules.names.name(j).trim().to_string();
                        Caption::EndsFullCombo {
                            judgment,
                            best: n == 1,
                        }
                    }
                    None => {
                        let s = steps.lone_after(from - 8.0)?;
                        touches.push(Touch::miss(s - 0.01, s + 0.01));
                        Caption::Cleared
                    }
                };
                PlayScene {
                    staging: Staging {
                        from,
                        touches,
                        ..Staging::default()
                    },
                    restarted: None,
                    caption,
                    results: true,
                }
            }
            // Every step missed from however long before (or after) the
            // start runs the life out by its moment; on into the results.
            Line::Failed => {
                let from = before(mid, 0.4);
                let found = (-8..=24).map(|k| f64::from(k) * 0.5).find_map(|x| {
                    let s = Staging {
                        from,
                        touches: vec![Touch::miss(from - x, f64::MAX)],
                        ..Staging::default()
                    };
                    let then = simulate(song, chart, rules, options, &s, from);
                    let later = simulate(song, chart, rules, options, &s, from + LEAD);
                    (!then.failed && later.failed).then_some(s)
                })?;
                PlayScene {
                    staging: found,
                    restarted: None,
                    caption: Caption::Failed,
                    results: true,
                }
            }
            _ => return None,
        };
    played.staging.example = Some(line);
    if let Some(again) = played.restarted.as_mut() {
        again.example = Some(line);
    }
    Some(played)
}

/// The full combo a play line is for (tests).
#[cfg(test)]
pub(crate) fn full_combo_of(line: Line) -> Option<ddi_engine::rules::FullCombo> {
    use ddi_engine::rules::FullCombo;
    match line {
        Line::FullComboW(1) => Some(FullCombo::MarvelousFC),
        Line::FullComboW(2) => Some(FullCombo::PerfectFC),
        Line::FullComboW(3) => Some(FullCombo::GreatFC),
        Line::FullCombo => Some(FullCombo::FC),
        _ => None,
    }
}
