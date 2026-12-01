//! What a stage's attack ledger needs of its chart, worked out on the
//! device that has the chart (`docs/plans/multiplayer-online-play.md`, "The
//! battle plan"): the checkpoints every four beats, the chart's sections
//! with room for shocks, and how far ahead the player reads. Practice's
//! ledger (`ddi_session::battle::attacks`) and an online room's plan
//! (`ddi_room::live::plan::BattlePlan`, offered by the picker's device and
//! compared by every other) are both made here, so that one chart gives one
//! plan everywhere.
//!
//! Here rather than in the session: the room's client offers and compares
//! the plan when it prepares a stage's song, before any play.

use ddi_chart::{Song, TICKS_PER_BEAT, Tick};
use ddi_engine::player::PlayOptions;
use ddi_engine::rules::JudgeTable;
use ddi_engine::scroll::SpeedMod;
use ddi_room::attacks::{ATTACKS, AttackRules, Cell, LEAD_V0, POWER_CLASSES_V0, Schedule, Section, Slot};
use ddi_room::live::plan::BattlePlan;

use super::room::StageRules;

/// The most checkpoints a stage has (a song of an hour at 240 BPM is
/// 3 600): a bound, never reached by a real chart.
pub const MAX_CHECKPOINTS: usize = 8_192;

/// Song seconds as microseconds.
pub fn micros(seconds: f64) -> i64 {
    (seconds * 1e6).round() as i64
}

/// Chart `chart` of `song`'s checkpoints under `rules` (song µs): every
/// `checkpoint_beats` from the first such beat to one step past the
/// chart's last note (a hold's end included).
pub fn checkpoints(song: &Song, chart: usize, rules: &AttackRules) -> Vec<i64> {
    let mut checkpoints = Vec::new();
    let Some(c) = song.charts.get(chart) else {
        return checkpoints;
    };
    let timing = c.timing(song);
    let last = c
        .notes
        .iter()
        .map(|n| n.kind.hold_end().unwrap_or(n.tick).0.max(n.tick.0))
        .max()
        .unwrap_or(0);
    let step = i64::from(rules.checkpoint_beats) * TICKS_PER_BEAT;
    let mut tick = step;
    while tick <= last + step && checkpoints.len() < MAX_CHECKPOINTS {
        checkpoints.push(micros(timing.seconds_at(Tick(tick))));
        tick += step;
    }
    checkpoints
}

/// The sections chart `chart` of `song` has room for shocks in under
/// `judge` (`ddi_engine::battle::schedule`, the engine's placement, drawn
/// from `seed`) for attacks of `shocks` shocks (a match's Shocks per
/// attack, `ddi_engine::battle::schedule_of`), as the ledger has them: a
/// slot every placement's beats from the chart's start, each section's
/// shocks timed, when it clears (its last shock and its window), over
/// for its recipient then.
pub fn schedule(
    song: &Song,
    chart: usize,
    judge: &JudgeTable,
    seed: u64,
    shocks: u32,
) -> Schedule {
    let Some(c) = song.charts.get(chart) else {
        return Schedule::default();
    };
    let timing = c.timing(song);
    let window = ddi_engine::battle::INJECTED_MINE_V0.window(judge);
    let every = i64::from(ddi_engine::battle::PLACEMENT.every_beats.max(1));
    let slots = ddi_engine::battle::schedule_of(song, chart, judge, seed, shocks as usize)
        .into_iter()
        .enumerate()
        .map(|(j, section)| Slot {
            start_us: micros(timing.seconds_at(Tick(j as i64 * every * TICKS_PER_BEAT))),
            section: section.map(|s| {
                let cells: Vec<Cell> = s
                    .cells
                    .iter()
                    .map(|h| Cell {
                        tick: h.tick.0,
                        lane: h.lane,
                        at_us: micros(timing.seconds_at(h.tick)),
                    })
                    .collect();
                let last = cells.iter().map(|c| c.at_us).max().unwrap_or(0);
                let clear = micros(last as f64 / 1e6 + window);
                Section {
                    cells,
                    clear_us: clear,
                }
            }),
        })
        .collect();
    Schedule { slots }
}

/// Stage battle plan of chart `chart` of `song` under the match's `rules`
/// (DDI, its difficulty and Boos), from the stage's seed (`seed_for`):
/// what the picker's device offers and every other compares
/// (`attacks-v4` with the stage's Attacks at once and Shocks per attack,
/// the engine's placement for that count, `power-classes-v0`).
///
/// Where the match's zero life steps down (`StageRules::steps_down`) the
/// sections are placed over the stage's chart and its ladder at once
/// (`ddi_engine::ladder::merged`), so one plan holds whatever chart a
/// competitor is on, and the plan names each rung's chart digest
/// (`BattlePlan::ladder`), so that every device proves it has the same.
pub fn plan(song: &Song, chart: usize, rules: &StageRules, seed: u64) -> BattlePlan {
    let judge = rules.build().judge;
    let placement = ddi_engine::battle::PLACEMENT;
    let ladder: Vec<usize> = if rules.adaptive() {
        ddi_engine::cpu::planned_ladder(song, chart)
            .into_iter()
            .map(|r| r.chart)
            .collect()
    } else {
        Vec::new()
    };
    let placed;
    let over = if ladder.is_empty() {
        song
    } else {
        placed = ddi_engine::ladder::merged(song, chart, &ladder);
        &placed
    };
    let checkpoints = checkpoints(song, chart, &ATTACKS);
    let notes = notes(song, chart, &ladder, &checkpoints);
    BattlePlan::new(
        ATTACKS.id,
        placement.id,
        POWER_CLASSES_V0.id,
        &rules.ruleset,
        seed,
        checkpoints,
        schedule(over, chart, &judge, seed, rules.shocks.count()),
    )
    .with_notes(notes)
    .with_ladder(
        ladder
            .iter()
            .map(|&r| song.chart_digest(r).to_string())
            .collect(),
    )
    .with_stage_rules(rules.changed_tag())
    .with_at_once(rules.at_once.limit())
    .with_shocks(rules.shocks.count())
}

/// Each of `checkpoints`' notes (`BattlePlan::notes`, room model revision
/// 24, `notes-v0`): how many of the notes a play of chart `chart` of
/// `song` (or of any rung of `ladder`, stepped to and from) can have had
/// judged before each checkpoint: those judged on a press or a release
/// (taps, holds' and rolls' heads, lifts; never mines, shocks, fakes or
/// what is never judged), a note of two charts at the same row and lane
/// once, whose time is less than `NOTES_AHEAD_US` past the checkpoint.
pub fn notes(song: &Song, chart: usize, ladder: &[usize], checkpoints: &[i64]) -> Vec<u32> {
    use ddi_chart::NoteKind;
    let mut rows: std::collections::BTreeMap<(i64, u8), i64> = std::collections::BTreeMap::new();
    for c in std::iter::once(chart).chain(ladder.iter().copied()) {
        let Some(ch) = song.charts.get(c) else {
            continue;
        };
        let timing = ch.timing(song);
        for n in &ch.notes {
            let judged = matches!(
                n.kind,
                NoteKind::Tap | NoteKind::HoldHead { .. } | NoteKind::RollHead { .. } | NoteKind::Lift
            );
            if judged {
                rows.entry((n.tick.0, n.lane))
                    .or_insert_with(|| micros(timing.seconds_at(n.tick)));
            }
        }
    }
    let mut times: Vec<i64> = rows.into_values().collect();
    times.sort_unstable();
    checkpoints
        .iter()
        .map(|&at| {
            let before = times.partition_point(|&t| t < at.saturating_add(ddi_room::live::plan::NOTES_AHEAD_US));
            u32::try_from(before).unwrap_or(u32::MAX)
        })
        .collect()
}

/// The first and last note of chart `chart` of `song`, song seconds.
fn note_span(song: &Song, chart: usize) -> Option<(f64, f64)> {
    let c = song.charts.get(chart)?;
    let timing = c.timing(song);
    let span = c
        .notes
        .iter()
        .map(|n| timing.seconds_at(n.tick))
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), t| {
            (a.min(t), b.max(t))
        });
    span.0.is_finite().then_some(span)
}

/// A stage's scroll speed raised so that its player's lead fits under
/// [`LEAD_V0`]'s cap (D5: an extreme slow setting would read further ahead
/// than an attack may wait): the speed `options` play chart `chart` of
/// `song` at, multiplied until the longest a note is shown before it is
/// judged leaves room for the warning and the delay; `None` where it fits
/// already.
pub fn raised_speed(song: &Song, chart: usize, options: &PlayOptions) -> Option<SpeedMod> {
    let c = song.charts.get(chart)?;
    let timing = c.timing(song);
    let (first, last) = note_span(song, chart)?;
    let cap = LEAD_V0.horizon_cap_us() as f64 / 1e6;
    let mut o = *options;
    let mut raised = false;
    for _ in 0..8 {
        let h = ddi_engine::battle::reading_horizon(&o, timing, first - 2.0, last);
        if h <= cap {
            break;
        }
        let k = h / cap * 1.05;
        o.scroll.speed = match o.scroll.speed {
            SpeedMod::XMod(m) => SpeedMod::XMod(m * k),
            SpeedMod::CMod(b) => SpeedMod::CMod(b * k),
        };
        raised = true;
    }
    raised.then_some(o.scroll.speed)
}

/// How far ahead (µs) a player reads chart `chart` of `song` under
/// `options` (their speed for the chart, raised where a stage with
/// attacks raises it: [`raised_speed`]): what a room makes their lead
/// from. Zero where the chart has no notes.
pub fn reading_horizon_us(song: &Song, chart: usize, options: &PlayOptions, attacks: bool) -> i64 {
    let Some(c) = song.charts.get(chart) else {
        return 0;
    };
    let Some((first, last)) = note_span(song, chart) else {
        return 0;
    };
    let mut o = *options;
    if attacks && let Some(speed) = raised_speed(song, chart, &o) {
        o.scroll.speed = speed;
    }
    micros(ddi_engine::battle::reading_horizon(
        &o,
        c.timing(song),
        first - 2.0,
        last,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ddi_chart::NoteKind;

    fn song() -> Song {
        ddi_library::scan::parse_simfile(
            include_str!("../../../../assets/songs/beatucada/Beatucada.ssc"),
            "ssc",
        )
        .unwrap()
    }

    /// The judged notes of chart `c` earlier than `before` µs.
    fn judged(song: &Song, c: usize, before: i64) -> u32 {
        let ch = &song.charts[c];
        let timing = ch.timing(song);
        ch.notes
            .iter()
            .filter(|n| {
                matches!(
                    n.kind,
                    NoteKind::Tap | NoteKind::HoldHead { .. } | NoteKind::RollHead { .. } | NoteKind::Lift
                )
            })
            .filter(|n| micros(timing.seconds_at(n.tick)) < before)
            .count() as u32
    }

    /// The rule sets the digests' fixture plans under: a hosted room's
    /// rules and their variations a plan reads (Adaptive's ladder, Shocks
    /// per attack, Attacks at once, Timing difficulty and Boos, When life
    /// runs out, a stage's rules changed during the match).
    fn fixture_rules() -> Vec<(&'static str, StageRules)> {
        use ddi_room::{AtEasiest, AttacksAtOnce, Charts, MatchDifficulty, ShocksPerAttack};
        let hosted = ddi_room::MatchRules::hosted();
        let with = |f: &dyn Fn(&mut ddi_room::MatchRules), changed: bool| {
            let mut r = hosted.clone();
            f(&mut r);
            let mut s = StageRules::of(&r);
            s.changed = changed;
            s.play_changed = changed;
            s
        };
        vec![
            ("hosted", with(&|_| {}, false)),
            ("adaptive", with(&|r| r.charts = Charts::Adaptive, false)),
            (
                "shocks2-once1",
                with(
                    &|r| {
                        r.shocks = ShocksPerAttack::Two;
                        r.at_once = AttacksAtOnce::One;
                    },
                    false,
                ),
            ),
            (
                "shocks8-nolimit",
                with(
                    &|r| {
                        r.shocks = ShocksPerAttack::Eight;
                        r.at_once = AttacksAtOnce::NoLimit;
                    },
                    false,
                ),
            ),
            (
                "hard-boos-out",
                with(
                    &|r| {
                        r.difficulty = MatchDifficulty::Hard;
                        r.boos = true;
                        r.easiest = AtEasiest::Out;
                        r.life_out_any_chart = false;
                    },
                    false,
                ),
            ),
            ("easy-changed", with(&|r| r.difficulty = MatchDifficulty::Easy, true)),
            (
                "adaptive-shocks6-changed",
                with(
                    &|r| {
                        r.charts = Charts::Adaptive;
                        r.shocks = ShocksPerAttack::Six;
                    },
                    true,
                ),
            ),
        ]
    }

    /// The bundled songs, read as the library reads them (their generated
    /// chart versions among their charts), by folder.
    fn bundled() -> Vec<(String, Song)> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/songs");
        let mut songs = Vec::new();
        for folder in std::fs::read_dir(&dir).unwrap() {
            let folder = folder.unwrap().path();
            for file in std::fs::read_dir(&folder).unwrap() {
                let file = file.unwrap().path();
                let ext = file.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
                if ext == "ssc" || ext == "sm" {
                    let text = String::from_utf8_lossy(&std::fs::read(&file).unwrap()).into_owned();
                    let name = folder.file_name().unwrap().to_string_lossy().into_owned();
                    songs.push((name, ddi_library::scan::parse_simfile(&text, &ext).unwrap()));
                }
            }
        }
        songs.sort_by(|a, b| a.0.cmp(&b.0));
        songs
    }

    /// Every plan the fixture names, as one line each: the song's folder,
    /// the chart's index and digest, the rule set and the plan's digest.
    /// Every chart under a hosted room's rules; each four-lane single
    /// chart under every rule set.
    fn fixture_lines() -> Vec<String> {
        let rules = fixture_rules();
        let mut lines = Vec::new();
        for (name, song) in bundled() {
            for c in 0..song.charts.len() {
                let digest = song.chart_digest(c).to_string();
                let seed = ddi_room::live::plan::seed_for(
                    &ddi_room::RoomId::new("Room000001"),
                    ddi_room::StageId(1 + c as u64),
                    &ddi_room::ChartKey::new(&digest),
                );
                let every = song.charts[c].layout == "dance-single";
                for (rule, r) in rules.iter().filter(|(n, _)| every || *n == "hosted") {
                    let p = plan(&song, c, r, seed);
                    lines.push(format!("{name}\t{c}\t{digest}\t{rule}\t{}", p.digest.as_str()));
                }
            }
        }
        lines
    }

    /// Round SP: the plans of the bundled songs under the fixture's rule
    /// sets have these digests (`battle_plan_digests.tsv`, written before
    /// the planner moved to a crate of its own, so that its move is shown
    /// to change no plan). `DDI_WRITE_PLAN_DIGESTS=1` writes the file.
    #[test]
    fn the_bundled_songs_plans_have_the_fixtures_digests() {
        let lines = fixture_lines();
        assert!(lines.len() > 200, "{} plans", lines.len());
        let text = lines.join("\n") + "\n";
        if std::env::var_os("DDI_WRITE_PLAN_DIGESTS").is_some() {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("src/state/battle_plan_digests.tsv");
            std::fs::write(path, &text).unwrap();
        }
        let fixture = include_str!("battle_plan_digests.tsv");
        for (want, got) in fixture.lines().zip(text.lines()) {
            assert_eq!(got, want, "a plan's digest moved");
        }
        assert_eq!(fixture.lines().count(), text.lines().count());
    }

    /// Room model revision 24: each checkpoint's notes are the chart's
    /// judged notes up to a second past it (every one of them by the
    /// last), and under a ladder at least each rung's own, every row of
    /// two charts once; they rise, and the plan carries them, its check
    /// passing.
    #[test]
    fn a_plans_notes_are_the_charts_judged_notes_by_each_checkpoint() {
        let song = song();
        let chart = song
            .charts
            .iter()
            .position(|c| c.layout == "dance-single" && c.difficulty == ddi_chart::Difficulty::Hard)
            .unwrap();
        let cps = checkpoints(&song, chart, &ATTACKS);
        let alone = notes(&song, chart, &[], &cps);
        assert_eq!(alone.len(), cps.len());
        for (k, &at) in cps.iter().enumerate() {
            assert_eq!(alone[k], judged(&song, chart, at + ddi_room::live::plan::NOTES_AHEAD_US));
        }
        assert_eq!(*alone.last().unwrap(), judged(&song, chart, i64::MAX));
        let ladder: Vec<usize> = ddi_engine::cpu::planned_ladder(&song, chart).into_iter().map(|r| r.chart).collect();
        assert!(!ladder.is_empty());
        let all = notes(&song, chart, &ladder, &cps);
        assert!(all.windows(2).all(|w| w[0] <= w[1]));
        for c in std::iter::once(chart).chain(ladder.iter().copied()) {
            let own = notes(&song, c, &[], &cps);
            assert!(all.iter().zip(&own).all(|(a, o)| a >= o), "chart {c}");
        }
        let sum: u32 = std::iter::once(chart).chain(ladder.iter().copied()).map(|c| judged(&song, c, i64::MAX)).sum();
        assert!(*all.last().unwrap() <= sum, "a row of two charts once");
        let mut rules = ddi_room::MatchRules::hosted();
        rules.charts = ddi_room::Charts::Adaptive;
        let plan = plan(&song, chart, &StageRules::of(&rules), 7);
        assert_eq!(plan.notes, all);
        assert_eq!(plan.check(), Ok(()));
        let plan = super::plan(&song, chart, &StageRules::of(&ddi_room::MatchRules::hosted()), 7);
        assert_eq!(plan.notes, alone);
    }
}
