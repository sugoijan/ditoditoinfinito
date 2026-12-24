//! A play's results as the results screen shows them
//! (plan `ui-core`, step 6.1): the engine's [`Results`] and the
//! ruleset it was played by, made [`ResultsData`]. Counts come from the
//! ruleset's tally (a per-row ruleset, DDR A, counts a jump once); the
//! panels from the timeline (every note). Also the mods line the results
//! and the song list share.

use ddi_chart::{Glyph, Layout};
use ddi_engine::judge::JudgeEventKind;
use ddi_engine::rules::ddr::flare_name;
use ddi_engine::rules::colors::Palette;
use ddi_engine::rules::{EmptyPress, FailType, JudgeNames};
use ddi_engine::{
    Appearance, AtOnce, Judgement, Results, Ruleset, ScrollAction, TimingCut, TransformOptions,
    Turn,
};

use ddi_l10n::UiText;
use ddi_l10n::msg::{mods as mm, results as rm};

use crate::state::history::{KeptPress, Lamp, Replay, ReplayCheck};
use crate::state::settings::Settings;

use super::data::{
    Hit, JudgementCount, LaneName, PanelKind, PanelSet, ResultsData, SongEntry, SongOffset, Window,
};

/// Hits needed before the mean error is offered as the song's offset.
pub const MIN_HITS_FOR_SONG_OFFSET: u32 = 20;

/// What a play's results are shown with, besides the engine's.
pub struct PlayInfo<'a> {
    pub results: &'a Results,
    /// The ruleset played by (its names, windows and gauge).
    pub ruleset: &'a Ruleset,
    pub layout: &'a Layout,
    pub song: SongEntry,
    /// The chart ("Hard 13 · Single").
    pub chart: String,
    /// Mods the summary leaves out (the speed, "reverse"), first.
    pub mods: Vec<String>,
    pub device_changed: bool,
    /// What happened to the background videos, as lines.
    pub video_notes: Vec<String>,
    /// The song's offset: as played, as set now (seconds); `None`: no
    /// editor (not a song).
    pub offset: Option<(f64, f64)>,
    /// Autoplayed (`&auto=1`, the song list's switch): never counted.
    pub autoplay: bool,
}

/// The results' marks beside the lamps, the same in every language
/// (`locales/ja/GLOSSARY.md`, "Never translated").
pub const REPLAY_MARK: &str = "REPLAY";
pub const FAILED_MARK: &str = "FAILED";
pub const AUTOPLAY_MARK: &str = "AUTOPLAY";
pub const ASSIST_MARK: &str = "ASSIST";


/// The EX score as the ruleset keeps it: its points of the chart's most,
/// or Simply Love's percentage (ITG FA+).
pub fn ex_text(score: &ddi_engine::ScoreView) -> Option<String> {
    // A readout, as the ruleset names it in every language.
    let ex = match (score.ex, score.max_ex, score.ex_percent) {
        (Some(ex), Some(max), _) => format!("EX {ex} / {max}"),
        (_, _, Some(p)) => format!("EX {:.2}%", p * 100.0),
        _ => return None,
    };
    Some(UiText::data(ex).into())
}

/// `names` as the screens show them: DDI's words in the player's
/// language where Options says so (`JudgeNames::shown`,
/// `ddi_l10n::judgments`), else as the ruleset has them. A kept play
/// keeps its tiers, never words, so it shows in the language of now.
pub fn shown_names(names: &JudgeNames) -> std::borrow::Cow<'_, JudgeNames> {
    match names.shown(ddi_l10n::judgments::ddi_word) {
        Some(shown) => std::borrow::Cow::Owned(shown),
        None => std::borrow::Cow::Borrowed(names),
    }
}

/// The color names of the tiers in `palette` (the ruleset's,
/// [`ddi_engine::rules::JudgeNames::palette`]), best first: the best
/// tier's (inside a W0 window where the ruleset has one: FA+'s blue
/// Fantastic, DDI's Absolute), then W2 to Miss.
pub fn tier_colors(palette: Palette) -> &'static [&'static str; 6] {
    match palette {
        Palette::StepMania => &[
            "Judgement.W1",
            "Judgement.W2",
            "Judgement.W3",
            "Judgement.W4",
            "Judgement.W5",
            "Judgement.Miss",
        ],
        Palette::Ddi => &[
            "Judgement.Ddi.W0",
            "Judgement.Ddi.W2",
            "Judgement.Ddi.W3",
            "Judgement.Ddi.W4",
            "Judgement.Ddi.W5",
            "Judgement.Ddi.Miss",
        ],
    }
}

/// The color name of a W1 outside the ruleset's W0 window in `palette`:
/// ITG FA+'s white Fantastic (Simply Love's), DDI's W1.
pub fn w1_outside_w0(palette: Palette) -> &'static str {
    match palette {
        Palette::StepMania => "Judgement.W1White",
        Palette::Ddi => "Judgement.Ddi.W1",
    }
}

/// One of a ruleset's tap tiers as the results list them: its name (the
/// ruleset's word, data in every language) and its color's name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tier {
    pub name: String,
    pub color: &'static str,
}

/// The tiers `ruleset` judges taps by, as its results list them, best
/// first and the misses last, each with how many `tally` counted: ITG
/// FA+'s Fantastics inside its inner window and the rest, DDI's best
/// word and then each tier by both its words. What a stage's standings
/// draw a competitor's judgments by ([`tier_counts`] travels in their
/// report, [`tiers`] names and colors them for everyone under the
/// match's ruleset).
fn tier_rows(ruleset: &Ruleset, tally: &ddi_engine::Tally) -> Vec<(Tier, u32)> {
    let shown = shown_names(&ruleset.names);
    let names = &*shown;
    let tier = |name: String, color: &'static str| Tier { name, color };
    let mut rows = Vec::new();
    for j in Judgement::ALL {
        let name = names.name(j).trim();
        if name.is_empty() || name == "—" || !(j.is_miss() || ruleset.judge.window(j).is_some()) {
            continue;
        }
        let count = tally.taps[j.index()];
        let both = |j: Judgement| {
            let (early, late) = names.sides(j);
            format!("{early} / {late}")
        };
        match (j, &names.w0) {
            (Judgement::W1, _) if ruleset.is_ddi() => {
                rows.push((
                    tier(names.word(j, 0.0, true).to_string(), tier_colors(names.palette)[0]),
                    tally.w0,
                ));
                rows.push((tier(both(j), w1_outside_w0(names.palette)), count.saturating_sub(tally.w0)));
            }
            (Judgement::W1, Some((blue, white))) => {
                rows.push((tier(blue.clone(), tier_colors(names.palette)[0]), tally.w0));
                rows.push((
                    tier(white.clone(), w1_outside_w0(names.palette)),
                    count.saturating_sub(tally.w0),
                ));
            }
            (j, _) if ruleset.is_ddi() && j.is_miss() => {
                rows.push((tier(names.sides(j).1.to_string(), tier_colors(names.palette)[5]), count));
            }
            (j, _) if ruleset.is_ddi() => rows.push((tier(both(j), tier_colors(names.palette)[j.index()]), count)),
            (j, _) => rows.push((
                tier(names.name(j).to_string(), tier_colors(names.palette)[j.index()]),
                count,
            )),
        }
    }
    rows
}

/// [`tier_rows`]' tiers alone: their names and colors under `ruleset`.
pub fn tiers(ruleset: &Ruleset) -> Vec<Tier> {
    tier_rows(ruleset, &ddi_engine::Tally::default())
        .into_iter()
        .map(|(t, _)| t)
        .collect()
}

/// [`tier_rows`]' counts alone, in [`tiers`]' order.
pub fn tier_counts(ruleset: &Ruleset, tally: &ddi_engine::Tally) -> Vec<u32> {
    tier_rows(ruleset, tally)
        .into_iter()
        .map(|(_, n)| n)
        .collect()
}

/// The panel sets every ruleset offers, its default first.
pub fn panel_sets() -> Vec<PanelSet> {
    let set = |name: &str, panels: &[PanelKind]| PanelSet {
        name: name.into(),
        panels: panels.to_vec(),
    };
    vec![
        set(
            "Overview",
            &[
                PanelKind::Timing,
                PanelKind::Life,
                PanelKind::Offsets,
                PanelKind::Beats,
            ],
        ),
        set(
            "Timing",
            &[PanelKind::Timing, PanelKind::Offsets, PanelKind::Beats],
        ),
        set("Song", &[PanelKind::Life, PanelKind::Lanes]),
    ]
}

/// The panel sets as the level shows them: every panel at both levels.
/// Stage 2 of plan `ui-levels` showed the timing's histogram and
/// the life alone at Basic; the maintainer put the rest back on
/// 2026-11-29 ("the results should show all the graphs even some of them
/// aren't considered 'simple'… the result screen looks a bit more empty
/// without them"). The one place to ask, should a level differ again.
pub fn panel_sets_shown() -> Vec<PanelSet> {
    panel_sets()
}

/// The song's timing editor at the results: always at Advanced; at Basic
/// (plan `ui-levels`, stage 2, the plan's open question 7) only
/// where the song has an offset already or this play suggests one 15 ms
/// or more away from it.
fn offset_shown(o: &SongOffset) -> bool {
    ddi_l10n::advanced()
        || o.current != 0.0
        || o.suggested.is_some_and(|s| (s - o.current).abs() >= 0.015)
}

/// The results' average timing at the Basic level: how early or late, in
/// words ("2.1 ms early"; on time where it rounds to 0.0).
fn average_timing(mean: f64) -> String {
    let ms = (mean * 1000.0).abs();
    let text = format!("{ms:.1}");
    let when = if text == "0.0" {
        "on_time"
    } else if mean < 0.0 {
        "early"
    } else {
        "late"
    };
    rm::average_timing(when, text).into()
}

/// The options a play was played with, as the start prompt says them
/// ("×2 · reverse · mirror"; a constant speed "C400").
pub fn options_line(o: &ddi_engine::player::PlayOptions) -> String {
    let speed = match o.scroll.speed {
        ddi_engine::scroll::SpeedMod::XMod(x) => format!("×{}", (x * 100.0).round() / 100.0),
        ddi_engine::scroll::SpeedMod::CMod(c) => format!("C{}", c.round()),
    };
    let mut parts = vec![speed];
    if o.scroll.reverse {
        parts.push(mm::reverse().into());
    }
    parts.extend(mods_summary(
        &o.transform,
        o.appearance,
        o.scroll.scroll_action,
        o.cover,
        None,
    ));
    parts.join(" · ")
}

/// The score as the ruleset gives it: money, else percent, else "—";
/// DDI's as its score, the proportional part plus the absolute score
/// ([`score_text_as`] for its percent).
pub fn score_text(r: &Results) -> String {
    score_text_as(r, false)
}

/// [`score_text`], a DDI score as its percent when `percent`
/// (`Settings::ddi_percent`).
pub fn score_text_as(r: &Results, percent: bool) -> String {
    r.score.text(percent).unwrap_or_else(|| "—".into())
}

/// The lamp: a full combo's kind (LIFE4's single digit perfects and its
/// clear under DDR A's rules), and "ASSIST" when notes were removed or
/// simplified.
pub fn lamp(r: &Results) -> Option<String> {
    // The game's marks, the same in every language.
    let lamp = match (Lamp::played(r).label(), r.assist) {
        (None, false) => return None,
        (None, true) => ASSIST_MARK.to_string(),
        (Some(fc), true) => format!("{fc} · {ASSIST_MARK}"),
        (Some(fc), false) => fc.to_string(),
    };
    Some(UiText::data(lamp).into())
}

/// The offset to offer from this play's mean error (seconds), when it is
/// worth offering: enough hits and a change of 2 ms or more from what was
/// played. Built on the offset played, so taking it twice does not add
/// the error twice. The screen offers it while it is not the offset set.
pub fn suggested_offset(r: &Results, played: f64) -> Option<f64> {
    let ms = |s: f64| (s * 1000.0).round() / 1000.0;
    let suggested = ms(played + r.mean_delta);
    (r.hits >= MIN_HITS_FOR_SONG_OFFSET && (suggested - played).abs() >= 0.002).then_some(suggested)
}

/// The judgments' rows of `tally` under `ruleset`, named by `names` (as
/// shown, [`shown_names`]): the tiers the ruleset has, named ("—" names
/// none) and judged (a disabled window counts nothing). `ddi`: the play
/// is DDI's own (W0 by its one word, then each tier by both its words;
/// with each tier's early and late counts where known, a kept play's
/// summary keeps none), its Boos a row of their own where they count.
pub fn judgement_counts(
    ruleset: &Ruleset,
    names: &JudgeNames,
    tally: &ddi_engine::Tally,
    ddi: Option<Option<&[[u32; 2]; 6]>>,
) -> Vec<JudgementCount> {
    let t = tally;
    let mut judgements: Vec<JudgementCount> = Judgement::ALL
        .iter()
        .filter(|j| {
            let name = names.name(**j).trim();
            !name.is_empty()
                && name != "—"
                && (j.is_miss() || ruleset.judge.window(**j).is_some() || t.taps[j.index()] > 0)
        })
        .flat_map(|j| {
            let count = t.taps[j.index()];
            if let Some(sides) = ddi {
                // DDI: W0 by its one word, then each tier by both its
                // words with its early and late counts.
                let (early, late) = names.sides(*j);
                let tier = |name: String, color: &str, count, sides| JudgementCount {
                    name: UiText::data(name).into(),
                    color: color.to_string(),
                    count,
                    sides,
                };
                let side = |j: Judgement| sides.map(|s| s[j.index()]);
                return match j {
                    Judgement::W1 => vec![
                        tier(
                            names.word(*j, 0.0, true).to_string(),
                            tier_colors(names.palette)[0],
                            t.w0,
                            None,
                        ),
                        tier(
                            format!("{early} / {late}"),
                            w1_outside_w0(names.palette),
                            count.saturating_sub(t.w0),
                            side(*j),
                        ),
                    ],
                    j if j.is_miss() => vec![tier(late.to_string(), tier_colors(names.palette)[5], count, None)],
                    j => vec![tier(
                        format!("{early} / {late}"),
                        tier_colors(names.palette)[j.index()],
                        count,
                        side(*j),
                    )],
                };
            }
            match (&names.w0, j) {
                // FA+: the Fantastics inside the W0 window and the rest.
                (Some((blue, white)), Judgement::W1) => vec![
                    JudgementCount {
                        name: UiText::data(blue).into(),
                        color: tier_colors(names.palette)[0].to_string(),
                        count: t.w0,
                        sides: None,
                    },
                    JudgementCount {
                        name: UiText::data(white).into(),
                        color: w1_outside_w0(names.palette).to_string(),
                        count: count.saturating_sub(t.w0),
                        sides: None,
                    },
                ],
                _ => vec![JudgementCount {
                    name: UiText::data(names.name(*j)).into(),
                    color: tier_colors(names.palette)[j.index()].to_string(),
                    count,
                    sides: None,
                }],
            }
        })
        .collect();
    // DDI with Boos on: the Boos a row of their own among the judgments,
    // in the Boo's color (the maintainer, 2026-11-13); off, no row.
    if ruleset.is_ddi() && ddi.is_some() && counts_strays(ruleset) {
        judgements.push(JudgementCount {
            name: ddi_l10n::judgments::word(ddi_l10n::judgments::Word::Boos)
                .unwrap_or_else(|| UiText::data(ddi_engine::rules::ddi::BOOS_WORD))
                .into(),
            color: "Judgement.Boo".to_string(),
            count: t.boo,
            sides: None,
        });
    }
    judgements
}

/// Where every stray press counts (FFR's Boo; DDI with Boos on).
fn counts_strays(ruleset: &Ruleset) -> bool {
    matches!(
        ruleset.judge.empty_press,
        EmptyPress::Boo | EmptyPress::BooFromFirstNote | EmptyPress::Guarded { .. }
    )
}

/// The stats of `tally` under `ruleset` before the combo: holds kept and
/// let go, ticks, mines and (outside a DDI play's own, `ddi`, whose Boos
/// are a judgment's row) stray presses counted.
pub fn tally_stats(ruleset: &Ruleset, names: &JudgeNames, tally: &ddi_engine::Tally, ddi: bool) -> Vec<(String, String)> {
    let t = tally;
    let judge = &ruleset.judge;
    let mut stats = Vec::new();
    // Rules that play only taps (FFR's) have no holds or mines to count.
    if !judge.taps_only {
        stats.push((
            // The ruleset's own names for a hold kept and let go.
            UiText::data(format!("{} / {}", names.held, names.let_go)).into(),
            format!("{} / {}", t.held, t.let_go),
        ));
    }
    if t.checkpoint_hit + t.checkpoint_miss > 0 {
        stats.push((
            rm::ticks().into(),
            format!("{} / {}", t.checkpoint_hit, t.checkpoint_miss),
        ));
    }
    if !judge.taps_only {
        stats.push((rm::mines_hit().into(), t.mine_hit.to_string()));
    }
    // Stray presses counted (always where every one counts): under DDI
    // their row is among the judgments where Boos are on, and a play
    // without them counts none.
    if !ddi && (t.boo > 0 || counts_strays(ruleset)) {
        stats.push((rm::stray_presses().into(), t.boo.to_string()));
    }
    stats
}

/// The timing's stats: the early and late hits (Early and Late under
/// DDI, `ddi`, never Fast and Slow) and the hits' mean offset and spread
/// (seconds; at the Basic level early or late in words, no spread).
pub fn timing_stats(ddi: bool, fast: u32, slow: u32, mean: f64, stddev: f64) -> Vec<(String, String)> {
    vec![
        (
            if ddi {
                rm::early_late().into()
            } else {
                rm::fast_slow().into()
            },
            format!("{fast} / {slow}"),
        ),
        (
            rm::mean_offset().into(),
            if ddi_l10n::advanced() {
                // A readout: the same in every language.
                UiText::data(format!(
                    "{} ms (σ {:.1})",
                    super::results::signed(mean * 1000.0, 1),
                    stddev * 1000.0
                ))
                .into()
            } else {
                // Basic (plan `ui-levels`, stage 2): early or
                // late in words, no spread.
                average_timing(mean)
            },
        ),
    ]
}

/// The results screen's data for a play.
pub fn results_data(p: &PlayInfo) -> ResultsData {
    let r = p.results;
    let shown = shown_names(&p.ruleset.names);
    let names = &*shown;
    let judgements = judgement_counts(p.ruleset, names, &r.tally, r.ddi.as_ref().map(|d| Some(&d.sides)));
    let judge = &p.ruleset.judge;
    let ddi = p.ruleset.is_ddi();
    let mut stats = tally_stats(p.ruleset, names, &r.tally, ddi && r.ddi.is_some());
    // DDI's display, where the play is its own.
    let percent = ddi && Settings::cached().ddi_percent();
    stats.push((rm::max_combo().into(), r.max_combo.to_string()));
    stats.extend(flare_stat(r));
    stats.extend(ffr_stats(r));
    // (Where DDI's lines start: they count up as the grade is revealed.)
    let ddi_lines = stats.len();
    stats.extend(ddi_stats(r, percent));
    stats.extend(timing_stats(ddi, r.fast, r.slow, r.mean_delta, r.stddev_delta));
    let hits = r
        .timeline
        .iter()
        .filter_map(|j| match j.kind {
            JudgeEventKind::Tap(t, delta) => Some(Hit {
                time: j.time,
                offset: (!t.is_miss()).then_some((delta * 1000.0) as f32),
                lane: j.lane,
                beat: j.beat,
            }),
            _ => None,
        })
        .collect();
    // FA+: the blue Fantastics' window first, the rest of the Fantastic
    // window white (the lanes panel counts what is short of the first).
    let w0 = judge.w0.map(|w0| {
        let ms = (judge.scaled(w0) * 1000.0) as f32;
        Window {
            early: ms,
            late: ms,
            color: tier_colors(names.palette)[0].to_string(),
        }
    });
    let windows = w0
        .into_iter()
        .chain(Judgement::ALL[..5].iter().filter_map(|j| {
            let w = judge.window(*j)?;
            Some(Window {
                early: (w.early * 1000.0) as f32,
                late: (w.late * 1000.0) as f32,
                color: if *j == Judgement::W1 && judge.w0.is_some() {
                    w1_outside_w0(names.palette)
                } else {
                    tier_colors(names.palette)[j.index()]
                }
                .to_string(),
            })
        }))
        .collect();
    let mut notes = Vec::new();
    if p.autoplay {
        notes.push(rm::note_autoplay().into());
    }
    if p.device_changed {
        notes.push(rm::note_device_changed().into());
    }
    notes.extend(fail_note(r, p.ruleset));
    notes.extend(p.video_notes.iter().cloned());
    let mut mods = p.mods.clone();
    mods.extend(mods_summary(
        &r.transform,
        r.appearance,
        r.scroll_action,
        r.cover,
        Some((r.lane_map.as_slice(), p.layout)),
    ));
    mods.extend(ruleset_summary(&p.ruleset.key()));
    let panel_sets = panel_sets_shown();
    // The main set, whatever the setting says: the others wait for a
    // picker (the tabs went; `Settings::results_panels` stays for it).
    let panel_set = 0;
    let stats_len = stats.len();
    ResultsData {
        // The chart, the ruleset by its name and the autoplay's mark:
        // data, each as named everywhere.
        line: if p.autoplay {
            format!(
                "{} · {} · {}",
                p.chart,
                UiText::data(&p.ruleset.name),
                UiText::data(AUTOPLAY_MARK)
            )
        } else {
            format!("{} · {}", p.chart, UiText::data(&p.ruleset.name))
        },
        mods: mods.join(" · "),
        // A record kept as autoplayed, judged from its log: the bot's.
        grade: if p.autoplay && ddi {
            ddi_engine::rules::ddi::bot_grade(&r.grade).to_string()
        } else {
            r.grade.clone()
        },
        next_grade: ddi_next_grade(r, names, p.autoplay),
        score: score_text_as(r, percent),
        ex: ex_text(&r.score),
        failed: r.failed,
        quit: r.quit,
        // The autoplayer's lamp would mean nothing: it says it played.
        lamp: if p.autoplay {
            Some(
                UiText::data(if r.assist {
                    format!("{AUTOPLAY_MARK} · {ASSIST_MARK}")
                } else {
                    AUTOPLAY_MARK.to_string()
                })
                .into(),
            )
        } else {
            lamp(r)
        },
        judgements,
        stats,
        notes,
        hits,
        windows,
        life: r.life.iter().map(|l| (l[0], l[1])).collect(),
        life_end: r.ended_at,
        danger: p.ruleset.gauge.danger_line(),
        lanes: lanes(p.layout),
        offset: p
            .offset
            .map(|(played, current)| SongOffset {
                played,
                current,
                suggested: suggested_offset(r, played),
            })
            .filter(offset_shown),
        panel_sets,
        panel_set,
        song: p.song.clone(),
        kind: Default::default(),
        reveal: grade_reveal(r, p.ruleset, p.autoplay, percent, ddi_lines, stats_len),
    }
}

/// `ruleset`'s grades its results climb, worst first, each with its
/// floor where it has one.
pub fn grade_ladder(ruleset: &Ruleset) -> Vec<(String, Option<f64>)> {
    use ddi_engine::rules::ddi;
    let table = &ruleset.grades;
    let mut ladder: Vec<(String, Option<f64>)> = table
        .tiers
        .iter()
        .rev()
        .map(|(name, min)| (name.clone(), Some(*min)))
        .collect();
    ladder.extend(table.all_w2.iter().map(|g| (g.clone(), None)));
    ladder.extend(table.all_w1.iter().map(|g| (g.clone(), None)));
    if table.is_ddi() {
        ladder.push((ddi::ABSOLUTE_DITO.to_string(), None));
    }
    ladder
}

/// How `r`'s grade is revealed on its results ([`super::results_reveal`]):
/// the ruleset's grades worst first (a bot's best as a bot's), the one
/// earned, each one's floor's share, and the numbers counted (the big
/// one; DDI's lines, from `ddi_lines` of `stats` stats). None where there
/// is nothing to climb: failed, quit, a grade outside the ruleset's (or
/// none), a ladder of one.
pub fn grade_reveal(
    r: &Results,
    ruleset: &Ruleset,
    autoplay: bool,
    percent: bool,
    ddi_lines: usize,
    stats: usize,
) -> Option<super::data::GradeReveal> {
    use super::data::{CountForm, Counted, GradeReveal};
    use ddi_engine::rules::{GradeBasis, ddi};
    if r.failed || r.quit || r.grade.is_empty() {
        return None;
    }
    let table = &ruleset.grades;
    let is_ddi = table.is_ddi();
    let ladder = grade_ladder(ruleset);
    // A bot's best is a bot's (an autoplay graded so as it played,
    // `Player::set_bot`, or a record kept as autoplayed).
    let bot = is_ddi && (autoplay || r.grade == ddi::ABSOLUTE_BOT);
    let earned = ladder
        .iter()
        .position(|(name, _)| *name == r.grade || (bot && ddi::bot_grade(name) == r.grade))?;
    if ladder.len() < 2 {
        return None;
    }
    // What the grades are read from (as `GradeTable::grade` reads it);
    // where that is the percent shown (no grade percent of its own), as
    // shown, in hundredths ("{:.2}%"), so that a grade held shows its
    // floor as the counted percent writes it (0.55004 is 55.00 %, and
    // C's 55.00 of it is all of it, not 54.99).
    let basis = match table.basis {
        GradeBasis::Money => r.score.money.unwrap_or(0) as f64,
        GradeBasis::Percent => match (r.score.grade_percent, r.score.ddi, r.score.percent) {
            (Some(g), _, _) => g,
            (None, None, Some(p)) => ddi_engine::rules::written_hundredths(p) as f64 / 10_000.0,
            (None, _, p) => p.unwrap_or(0.0),
        },
    };
    let mut shares = Vec::with_capacity(ladder.len());
    let mut last = 0.0;
    for (_, floor) in &ladder {
        if let Some(min) = floor {
            last = if basis > 0.0 {
                (min.max(0.0) / basis).clamp(0.0, 1.0)
            } else {
                0.0
            };
        }
        shares.push(last);
    }
    // A score counts at once; a percent (the letters' thresholds read
    // it, or the accuracy beside it) stays with the wheel.
    let whole = |v: f64| Counted {
        value: v,
        form: CountForm::Whole,
        at_once: true,
    };
    let hundredths = |v: i64| Counted {
        value: ddi::shown_hundredths(v) as f64,
        form: CountForm::Hundredths,
        at_once: false,
    };
    let score = counted_score(&r.score, percent);
    // DDI's lines ([`ddi_stats`]): the score or the percent, the
    // accuracy, the combo part.
    let mut counted = vec![None; stats];
    if let Some(d) = &r.score.ddi
        && ddi_lines + 3 <= stats
    {
        counted[ddi_lines] = Some(if percent {
            whole(d.score as f64)
        } else {
            hundredths(d.percent)
        });
        counted[ddi_lines + 1] = Some(hundredths(d.accuracy));
        counted[ddi_lines + 2] = Some(whole(d.combo as f64));
    }
    let mut names: Vec<String> = ladder.into_iter().map(|(name, _)| name).collect();
    if bot {
        for n in &mut names {
            *n = ddi::bot_grade(n).to_string();
        }
    }
    Some(GradeReveal {
        ladder: names,
        earned,
        shares,
        score,
        stats: counted,
    })
}

/// The score the results count up to: the number shown of it
/// (`ScoreView::shown_number`, as the HUD's count has it), a whole number
/// at once, a percent with the grade's wheel.
fn counted_score(score: &ddi_engine::ScoreView, percent: bool) -> Option<super::data::Counted> {
    let (value, form) = score.shown_number(percent)?;
    Some(super::data::Counted {
        value,
        form,
        at_once: form == super::data::CountForm::Whole,
    })
}

/// A DDR A play's FLARE rank and FLARE SKILL points, as the results'
/// stats say them ("FLARE VII · 944 points"), where it kept a rank: none
/// failed, nor (points) assisted or of a chart level DDR has not.
pub fn flare_stat(r: &Results) -> Option<(String, String)> {
    let ddr = r.ddr.as_ref()?;
    let rank = ddr.flare?;
    // The rank as DDR names it; its points in the language's words.
    let rank_text = (rank > 0).then(|| UiText::data(format!("FLARE {}", flare_name(rank))));
    let value = match (rank_text, ddr.points) {
        (Some(rank), Some(points)) => format!("{rank} · {}", rm::flare_points(points)),
        (Some(rank), None) => rank.into(),
        (None, Some(points)) => rm::flare_points(points).into(),
        (None, None) => return None,
    };
    Some((rm::flare_skill().into(), value))
}

/// A DDI play's score or percent, the one the big number (the score, or
/// with `percent` the percent) does not show, then its accuracy (the
/// points over the most, nine tenths of the percent since
/// `ddi-percent-v1`), then its combo part (what its combos added to the
/// score, `ddi-combo-v0`). The score is the proportional part, the
/// absolute score and the combo part together
/// (`ddi_engine::rules::ddi::DdiScoreView::score`); the absolute score
/// has no line of its own.
pub fn ddi_stats(r: &Results, percent: bool) -> Vec<(String, String)> {
    ddi_score_stats(&r.score, percent)
}

/// [`ddi_stats`] of a score as kept (a kept play's summary's).
pub fn ddi_score_stats(score: &ddi_engine::ScoreView, percent: bool) -> Vec<(String, String)> {
    let Some(d) = &score.ddi else {
        return Vec::new();
    };
    // Readouts: the same in every language.
    vec![
        if percent {
            (rm::ddi_score().into(), d.score.to_string())
        } else {
            (
                rm::ddi_percent().into(),
                UiText::data(format!("{}%", d.percent_text())).into(),
            )
        },
        (
            rm::ddi_accuracy().into(),
            UiText::data(format!("{}%", d.accuracy_text())).into(),
        ),
        (rm::ddi_combo().into(), d.combo.to_string()),
    ]
}

/// The quiet line under a DDI play's grade: what the next letter up would
/// have taken ([`ddi_engine::rules::ddi_hint::next_hint`], `next-hint-v1`:
/// of every kind of change, the one with the fewest notes changed), a
/// message a kind, the judgment words as the results show them (`names`,
/// in the player's judgment words). None for another ruleset, a failed,
/// quit or autoplayed play, Absolute Dito, a play without its combo's
/// course (staged with a combo given) and where no change reaches it.
pub fn ddi_next_grade(r: &Results, names: &JudgeNames, autoplay: bool) -> Option<String> {
    use ddi_engine::rules::ddi_hint::{Aim, Change, next_hint};
    let d = r.score.ddi.as_ref()?;
    if r.failed || r.quit || autoplay || r.ddi.is_none() {
        return None;
    }
    let hint = next_hint(d, &r.tally, r.course.as_ref()?)?;
    let grade = || UiText::data(crate::state::history::list_grade(hint.grade));
    let w0 = names
        .w0
        .as_ref()
        .map_or(ddi_engine::rules::ddi::W0_WORD, |(inside, _)| inside.as_str());
    let word = |aim: Aim| {
        UiText::data(match aim {
            Aim::W0 => w0,
            Aim::W1 => names.name(Judgement::W1),
            Aim::W2 => names.name(Judgement::W2),
        })
    };
    let line = match hint.change {
        Change::Better { aim: Aim::W0, more, had } => {
            rm::ddi_next_more_top(grade(), more, word(Aim::W0), had)
        }
        Change::Better { aim, more, had } => rm::ddi_next_more(grade(), more, word(aim), had),
        Change::FullCombo { breaks } => rm::ddi_next_full_combo(grade(), breaks),
        Change::FullComboAnd { aim, more, .. } => {
            rm::ddi_next_full_combo_and(grade(), more, word(aim))
        }
        Change::Fewer { tier, fewer, had } => rm::ddi_next_fewer(
            grade(),
            fewer,
            UiText::data(names.name(tier)),
            UiText::data(names.name(Judgement::W3)),
            had,
        ),
        // In a battle's stage its shocks count as mines.
        Change::Mines { fewer, had } if r.battle_mines.is_some() => {
            rm::ddi_next_mines_shocks(grade(), fewer, had)
        }
        Change::Mines { fewer, had } => rm::ddi_next_mines(grade(), fewer, had),
        Change::Dropped { fewer, had } => rm::ddi_next_dropped(grade(), fewer, had),
        Change::Boos { fewer, had } => rm::ddi_next_boos(
            grade(),
            fewer,
            UiText::data(names.boo.as_deref().unwrap_or(ddi_engine::rules::ddi::BOO_WORD)),
            ddi_l10n::judgments::word(ddi_l10n::judgments::Word::Boos)
                .unwrap_or_else(|| UiText::data(ddi_engine::rules::ddi::BOOS_WORD)),
            had,
        ),
        Change::Absolute {
            taps,
            dropped: 0,
            mines: 0,
            boos: 0,
        } => rm::ddi_next_absolute(grade(), word(Aim::W0), taps),
        Change::Absolute { .. } => {
            rm::ddi_next_absolute_all(grade(), word(Aim::W0), hint.change.notes())
        }
    };
    Some(line.into())
}

/// An FFR play's total score and raw goods, as R^3's results show them
/// beside its raw score (the score shown).
pub fn ffr_stats(r: &Results) -> Vec<(String, String)> {
    let Some(ffr) = &r.ffr else {
        return Vec::new();
    };
    vec![
        (rm::ffr_total_score().into(), ffr.total.to_string()),
        (rm::ffr_raw_goods().into(), ffr.raw_goods_text()),
    ]
}

/// What the fail type made of an empty life bar, where it changed the
/// outcome: a play failed at once ends there, as it always did; one
/// played on, or not failed, says when the bar emptied.
pub fn fail_note(r: &Results, ruleset: &Ruleset) -> Option<String> {
    let at = clock(r.gauge_failed_at?);
    let at = at.as_str();
    // DDI's Practice: failed, and played on.
    if let Some(ddi) = &ruleset.ddi {
        return ddi.practice.then(|| rm::note_practice(at).into());
    }
    Some(
        match ruleset.stepmania.fail {
            FailType::Immediate => return None,
            FailType::ImmediateContinue => rm::note_fail_delayed(at),
            FailType::EndOfSong if r.failed => rm::note_fail_at_end(at),
            FailType::EndOfSong => rm::note_not_failed_at_end(at),
            FailType::Off => rm::note_not_failed_off(at),
        }
        .into(),
    )
}

/// A song second as `m:ss`, floored: the time as a clock read it then
/// (`data::clock` rounds, for a length).
fn clock(seconds: f32) -> String {
    let s = seconds.max(0.0).floor() as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

/// Results of a replay or a kept play: marked so, with when it was
/// played, and no song offset editor (they change nothing).
pub fn mark_replay(data: &mut ResultsData, kind: super::data::ResultsKind, when: &str) {
    data.kind = kind;
    data.offset = None;
    data.line = format!("{} · {}", data.line, UiText::data(REPLAY_MARK));
    if !when.is_empty() {
        data.notes.insert(0, when.to_string());
    }
}

/// The notes under a play's results, in order: why its video was turned
/// off, a movie's trouble, why the play could not be saved, how a replay
/// judged differently (`check`) and that a kept play (`replay`) was
/// judged by an older version. `save_error` is what the storage said.
pub fn results_notes(
    video_off: Option<ddi_platform::video::StopReason>,
    video_trouble: Option<&ddi_platform::video::VideoTrouble>,
    save_error: Option<&str>,
    check: Option<&ReplayCheck>,
    replay: Option<&Replay>,
) -> Vec<String> {
    let mut notes = Vec::new();
    if let Some(reason) = video_off {
        notes.push(
            match reason {
                ddi_platform::video::StopReason::DroppedFrames => rm::note_video_dropped_frames(),
                ddi_platform::video::StopReason::DecoderBehind => rm::note_video_decoder_behind(),
            }
            .into(),
        );
    }
    if let Some(t) = video_trouble {
        notes.push(super::failures::video_trouble_text(t).into());
    }
    if let Some(e) = save_error {
        notes.push(rm::note_not_saved(super::errors::error_text(e)).into());
    }
    notes.extend(check.map(ReplayCheck::notes).unwrap_or_default());
    notes.extend(replay.and_then(Replay::rejudged_note));
    notes.extend(replay.and_then(Replay::older_judge_note));
    notes
}

/// The note under a play's results when the dancing hand was turned off
/// for the rest of it because frames were being dropped with it on
/// (`ddi_session::hand_load`), as the video's note says of a movie.
pub fn hand_off_note() -> String {
    rm::note_hand_dropped_frames().into()
}

/// The notes under a play's results on the correction its presses had, at
/// the Advanced level alone: one a kind of device corrected
/// (`crate::state::presses`).
pub fn press_notes(presses: &[KeptPress]) -> Vec<String> {
    presses
        .iter()
        .filter(|p| p.by != 0.0 && ddi_l10n::advanced())
        .map(|p| {
            let ms = super::results::signed(p.by * 1000.0, 1);
            rm::note_presses_corrected(p.kind.name(), ms).into()
        })
        .collect()
}

/// The results' song offset editor's action: song `id`'s offset saved
/// in the settings.
pub fn song_offset_saver(id: String) -> super::results::OffsetFn {
    std::rc::Rc::new(move |seconds| {
        let mut settings = Settings::load();
        settings.set_song_offset(&id, seconds);
        settings.save();
    })
}

/// The layout's lanes, named (`data::lane_name`).
pub fn lanes(layout: &Layout) -> Vec<LaneName> {
    layout
        .lanes
        .iter()
        .enumerate()
        .map(|(i, l)| LaneName {
            symbol: lane_symbol(&l.glyph).to_string(),
            label: super::data::lane_name(layout, i).into(),
        })
        .collect()
}

/// One label per option that differs from the default, the lane cover
/// last, empty when none does. With `lane_map` (`take_from[new_lane] = old_lane`) and the layout
/// played, a shuffle also shows the resulting order: lane `i` shows the
/// symbol of old lane `take_from[i]`.
pub fn mods_summary(
    transform: &TransformOptions,
    appearance: Appearance,
    scroll_action: ScrollAction,
    cover: ddi_engine::cover::LaneCover,
    lane_map: Option<(&[u8], &Layout)>,
) -> Vec<String> {
    let mut out: Vec<UiText> = Vec::new();
    match transform.turn {
        Turn::Off => {}
        Turn::Mirror => out.push(mm::mirror()),
        Turn::Left => out.push(mm::left()),
        Turn::Right => out.push(mm::right()),
        Turn::Shuffle => out.push(match lane_map.and_then(shuffle_order) {
            Some(order) => mm::shuffle_order(order),
            None => mm::shuffle(),
        }),
    }
    match appearance {
        Appearance::Visible => {}
        Appearance::Hidden => out.push(mm::hidden()),
        Appearance::Sudden => out.push(mm::sudden()),
        Appearance::HiddenSudden => out.push(mm::hidden_sudden()),
        Appearance::Stealth => out.push(mm::stealth()),
    }
    match scroll_action {
        ScrollAction::Normal => {}
        ScrollAction::Boost => out.push(mm::boost()),
        ScrollAction::Brake => out.push(mm::brake()),
        ScrollAction::Wave => out.push(mm::wave()),
    }
    match transform.cut {
        TimingCut::Off => {}
        TimingCut::Quarters => out.push(mm::quarters()),
        TimingCut::Eighths => out.push(mm::eighths()),
    }
    match transform.at_once {
        AtOnce::Any => {}
        AtOnce::Two => out.push(mm::up_to_two()),
        AtOnce::One => out.push(mm::no_jumps()),
    }
    if transform.no_holds {
        out.push(mm::no_holds());
    }
    if transform.no_stretch {
        out.push(mm::no_stretch());
    }
    out.extend(cover_label(cover));
    out.into_iter().map(String::from).collect()
}

/// The lane cover as the mods line says it ("sudden+ 33%"), when on.
pub fn cover_label(cover: ddi_engine::cover::LaneCover) -> Option<UiText> {
    use ddi_engine::cover::CoverMode;
    let (hidden, sudden) = cover.drawn();
    let pct = |f: f32| (f * 100.0).round() as u32;
    match cover.mode {
        CoverMode::Off => None,
        CoverMode::Sudden => Some(mm::cover_sudden(pct(sudden))),
        CoverMode::Hidden => Some(mm::cover_hidden(pct(hidden))),
        CoverMode::HiddenSudden => Some(mm::cover_both(pct(hidden), pct(sudden))),
    }
}

/// What a play's rules say on the mods line beyond the ruleset's name:
/// StepMania's options ([`rules_summary`]) and DDI's ([`ddi_summary`])
/// that differ from their defaults.
pub fn ruleset_summary(key: &ddi_engine::rules::RulesetKey) -> Vec<String> {
    let mut out = rules_summary(&key.stepmania);
    out.extend(key.ddi.iter().flat_map(ddi_summary));
    out
}

/// DDI's options that differ from their defaults, as the mods line says
/// them ("hard timing", "Boos", "practice").
pub fn ddi_summary(o: &ddi_engine::rules::ddi::DdiOptions) -> Vec<String> {
    use ddi_engine::rules::ddi::Difficulty;
    let mut out: Vec<UiText> = Vec::new();
    match o.difficulty {
        Difficulty::Easy => out.push(mm::ddi_easy()),
        Difficulty::Normal => {}
        Difficulty::Hard => out.push(mm::ddi_hard()),
    }
    if o.boos {
        out.push(mm::ddi_boos());
    }
    if o.practice {
        out.push(mm::ddi_practice());
    }
    out.into_iter().map(String::from).collect()
}

/// StepMania's options that differ from their defaults, as the mods line
/// says them ("fail off", "life 6", "judge 5"; a DDR gauge by its name):
/// `StepManiaOptions::summary` in the language.
pub fn rules_summary(o: &ddi_engine::rules::StepManiaOptions) -> Vec<String> {
    use ddi_engine::rules::LifeType;
    let mut out: Vec<UiText> = Vec::new();
    match o.fail {
        FailType::Immediate => {}
        FailType::ImmediateContinue => out.push(mm::fail_delayed()),
        FailType::EndOfSong => out.push(mm::fail_at_end()),
        FailType::Off => out.push(mm::fail_off()),
    }
    let s = o.sanitized();
    if s.gauge != ddi_engine::rules::ddr::DdrGauge::Normal {
        // DDR's gauges by DDR's names.
        out.push(UiText::data(s.gauge.name()));
    }
    if s.life_type == LifeType::Battery {
        out.push(mm::battery(s.lives));
    }
    if s.life != ddi_engine::rules::StepManiaOptions::DEFAULT_LEVEL {
        out.push(mm::life(s.life));
    }
    if s.judge != ddi_engine::rules::StepManiaOptions::DEFAULT_LEVEL {
        out.push(mm::judge(
            ddi_engine::rules::StepManiaOptions::judge_name(s.judge).as_str(),
        ));
    }
    out.into_iter().map(String::from).collect()
}

/// The lanes' symbols after the lane map, a space between pads, or `None`
/// when the map does not fit the layout.
fn shuffle_order((take_from, layout): (&[u8], &Layout)) -> Option<String> {
    if take_from.len() != layout.lane_count() {
        return None;
    }
    let mut out = String::new();
    for (new, &old) in take_from.iter().enumerate() {
        if new > 0 && layout.lanes[new].pad != layout.lanes[new - 1].pad {
            out.push(' ');
        }
        out.push_str(lane_symbol(&layout.lanes.get(usize::from(old))?.glyph));
    }
    Some(out)
}

/// A one-character symbol for a lane.
pub fn lane_symbol(glyph: &Glyph) -> &'static str {
    match glyph {
        Glyph::Arrow { rotation_deg } => {
            // 0 = left, 90 = up, clockwise in 45° steps.
            const ARROWS: [&str; 8] = ["←", "↖", "↑", "↗", "→", "↘", "↓", "↙"];
            let step = (rotation_deg / 45.0).round() as i64;
            ARROWS[step.rem_euclid(8) as usize]
        }
        Glyph::Center => "■",
        Glyph::Onigiri => "◉",
        _ => "●",
    }
}

#[cfg(test)]
mod tests {
    use ddi_chart::Layout;
    use ddi_engine::judge::JudgeEventKind;
    use ddi_engine::player::Judged;
    use ddi_engine::rules::{FullCombo, presets};
    use ddi_engine::{Judgement, Results, ScoreView, Tally};

    use super::*;

    fn results(taps: [u32; 6]) -> Results {
        Results {
            tally: Tally {
                taps,
                held: 3,
                let_go: 1,
                mine_hit: 2,
                ..Tally::default()
            },
            max_combo: 40,
            score: ScoreView {
                percent: Some(0.9677),
                ..ScoreView::default()
            },
            grade: "A".into(),
            full_combo: FullCombo::None,
            failed: false,
            quit: false,
            fast: 4,
            slow: 5,
            hits: 30,
            late_edges: 0,
            mean_delta: -0.0021,
            stddev_delta: 0.0098,
            transform: Default::default(),
            lane_map: vec![0, 1, 2, 3],
            seed: 1,
            appearance: Default::default(),
            cover: Default::default(),
            scroll_action: Default::default(),
            assist: false,
            timeline: Vec::new(),
            life: vec![[0.0, 0.5], [10.0, 0.6]],
            gauge_failed_at: None,
            ended_at: None,
            ddr: None,
            ffr: None,
            battle_mines: None,
            ddi: None,
            steps: Vec::new(),
            course: None,
            holds: None,
        }
    }

    fn info<'a>(r: &'a Results, rules: &'a Ruleset, layout: &'a Layout) -> PlayInfo<'a> {
        PlayInfo {
            results: r,
            ruleset: rules,
            layout,
            song: SongEntry::default(),
            chart: "Hard 13 · Single".into(),
            mods: vec!["×2.5".into()],
            device_changed: false,
            video_notes: Vec::new(),
            offset: Some((0.0, 0.0)),
            autoplay: false,
        }
    }

    fn single() -> Layout {
        Layout::builtin("dance-single").unwrap()
    }

    /// The results' life line (round BT2): a finished play's to the
    /// song's end as before; a quit's to its quit, nothing past it, with
    /// notes judged and with none; none where it stopped before its first
    /// second. The axis stays the song's (`ResultsScreen::length`).
    #[test]
    fn the_life_line_ends_where_the_play_ended() {
        let (rules, layout) = (presets::itg(), single());
        let line = |r: &Results| results_data(&info(r, &rules, &layout)).life_line(150.0);
        // Finished: unchanged, to the song's end.
        let finished = results([10, 0, 0, 0, 0, 0]);
        assert_eq!(
            line(&finished),
            [(0.0, 0.5), (10.0, 0.5), (10.0, 0.6), (150.0, 0.6)]
        );
        // Quit part-way, notes judged: to the quit.
        let mut judged = finished.clone();
        judged.quit = true;
        judged.ended_at = Some(42.5);
        assert_eq!(
            line(&judged),
            [(0.0, 0.5), (10.0, 0.5), (10.0, 0.6), (42.5, 0.6)]
        );
        // Quit with nothing judged: the start's life, to the quit.
        let mut none = judged.clone();
        none.life = vec![[0.0, 0.5]];
        none.ended_at = Some(3.0);
        assert_eq!(line(&none), [(0.0, 0.5), (3.0, 0.5)]);
        // Quit before the song's first second: no line.
        none.ended_at = Some(0.0);
        assert!(line(&none).is_empty());
        // A fail stopped at its last change: its line ends there.
        let mut failed = finished.clone();
        failed.failed = true;
        failed.life = vec![[0.0, 0.5], [20.0, 0.0]];
        failed.ended_at = Some(20.0);
        assert_eq!(
            line(&failed),
            [(0.0, 0.5), (20.0, 0.5), (20.0, 0.0), (20.0, 0.0)]
        );
    }

    fn names(d: &ResultsData) -> Vec<&str> {
        d.judgements.iter().map(|j| j.name.as_str()).collect()
    }

    /// A stage's standings name and color a competitor's judgments by
    /// the match's ruleset: its tiers are the results' rows, with their
    /// counts, under ITG, ITG FA+ and DDI.
    #[test]
    fn the_tiers_are_the_results_rows_with_their_counts() {
        use ddi_engine::rules::ddi::{self, DdiOptions, DdiResult};
        ddi_platform::storage::install(std::rc::Rc::new(
            ddi_platform::storage::MemoryStore::default(),
        ));
        let layout = single();
        for rules in [
            presets::itg(),
            presets::by_id("itg-fa+").unwrap(),
            ddi::ruleset(&DdiOptions::default()),
        ] {
            let mut r = results([30, 4, 2, 1, 3, 5]);
            if rules.judge.w0.is_some() {
                r.tally.w0 = 20;
            }
            if rules.is_ddi() {
                r.ddi = Some(DdiResult {
                    lamp: ddi::Lamp::Clear,
                    sides: [[0; 2]; 6],
                });
            }
            let d = results_data(&info(&r, &rules, &layout));
            let rows: Vec<(String, String, u32)> = d
                .judgements
                .iter()
                .map(|j| (j.name.clone(), j.color.clone(), j.count))
                .collect();
            let tiers: Vec<(String, String, u32)> = tiers(&rules)
                .into_iter()
                .zip(tier_counts(&rules, &r.tally))
                .map(|(t, n)| (UiText::data(t.name).into(), t.color.to_string(), n))
                .collect();
            assert_eq!(tiers, rows, "{}", rules.id);
            assert_eq!(
                tier_counts(&rules, &r.tally).iter().sum::<u32>(),
                r.tally.taps.iter().sum::<u32>(),
                "{}: every tap is in a tier",
                rules.id
            );
        }
    }

    /// DDI's words in the player's language (round 4): a kept play keeps
    /// its tiers, so its results show the words of now, in Japanese with
    /// the option on and in English with it off; colors from DDI's set.
    #[test]
    fn a_ddi_play_s_words_follow_the_language_and_the_option() {
        use ddi_engine::rules::ddi::{self, DdiOptions, DdiResult};
        let layout = single();
        let rules = ddi::ruleset(&DdiOptions::default());
        let mut r = results([30, 4, 2, 1, 0, 1]);
        r.tally.w0 = 20;
        r.ddi = Some(DdiResult {
            lamp: ddi::Lamp::Clear,
            sides: [[4, 6], [1, 3], [1, 1], [0, 1], [0, 0], [0, 0]],
        });
        assert!(ddi_l10n::force("ja"));
        let d = results_data(&info(&r, &rules, &layout));
        let shown: Vec<(String, String)> = d
            .judgements
            .iter()
            .map(|j| (j.name.clone(), j.color.clone()))
            .collect();
        use ddi_l10n::judgments::{Words, set_words};
        set_words(Words::English);
        let english = results_data(&info(&r, &rules, &layout));
        let english = names(&english);
        set_words(Words::Game);
        ddi_l10n::unforce();
        ddi_l10n::choose(Some("en"));
        // Japanese's words under English menus.
        set_words(Words::In(ddi_l10n::find("ja").unwrap()));
        let japanese = results_data(&info(&r, &rules, &layout));
        set_words(Words::Game);
        assert_eq!(names(&japanese)[1], "オーサム / アメージング");
        assert_eq!(
            shown,
            [
                ("アブソリュート", "Judgement.Ddi.W0"),
                ("オーサム / アメージング", "Judgement.Ddi.W1"),
                ("ファンタスティック / グロリアス", "Judgement.Ddi.W2"),
                ("ナイス / グレート", "Judgement.Ddi.W3"),
                ("オーケー / グッド", "Judgement.Ddi.W4"),
                ("ハヤトチリ / マニアワズ", "Judgement.Ddi.W5"),
                ("ミス", "Judgement.Ddi.Miss"),
            ]
            .map(|(a, b)| (a.to_string(), b.to_string()))
        );
        assert_eq!(english[1], "Awesome / Amazing");
        // Another ruleset's names never change.
        assert!(ddi_l10n::force("ja"));
        let itg = presets::itg();
        let d = results_data(&info(&r, &itg, &layout));
        ddi_l10n::unforce();
        ddi_l10n::choose(Some("en"));
        assert_eq!(d.judgements[0].name, "Fantastic");
        assert_eq!(d.judgements[0].color, "Judgement.W1");
    }

    /// A DDI play's results: W0 by its word, each tier by both words with
    /// its early and late counts, Early and Late (never Fast and Slow),
    /// Held and Off, Boos when on, the score (the proportional part, the
    /// absolute score and the combo part) with its percent and its combo
    /// part, the lamp by name, and a bot's grade.
    /// Round U: the Accuracy line beside the Percent (nine tenths of it
    /// and a tenth of the combo), and under the grade what the next letter
    /// would have taken, in W1's word; none for a failed, quit or
    /// autoplayed play.
    #[test]
    fn a_ddi_play_shows_its_accuracy_and_what_the_next_letter_takes() {
        use ddi_engine::rules::ddi::{self, DdiOptions, DdiResult, DdiScoreView, Lamp};
        ddi_platform::storage::install(std::rc::Rc::new(
            ddi_platform::storage::MemoryStore::default(),
        ));
        let layout = single();
        let rules = ddi::ruleset(&DdiOptions::default());
        // A full combo of 300: 180 W1, 100 W2, 20 W3.
        let mut r = results([180, 100, 20, 0, 0, 0]);
        let max = ddi::full_combo_points(300);
        let view = DdiScoreView::of(13_500, 15_000, 0).with_max(max).with_combo(max);
        r.score = ScoreView {
            percent: Some(view.fraction()),
            ddi: Some(view),
            ..ScoreView::default()
        };
        r.grade = "S".into();
        r.ddi = Some(DdiResult {
            lamp: Lamp::FullCombo,
            sides: [[0, 0]; 6],
        });
        // The combo's course: one run of 300, a hold let go of one unit
        // (and no mine, which would have broken it).
        r.tally.mine_hit = 0;
        let mut course = ddi_engine::rules::ddi_hint::Course::new();
        (0..300).for_each(|_| course.continued());
        course.let_go(1);
        r.course = Some(course);
        let d = results_data(&info(&r, &rules, &layout));
        let stat = |label: &str| d.stats.iter().find(|(l, _)| l == label).map(|(_, v)| v.as_str());
        assert_eq!(stat("Percent"), Some("91.00%"));
        assert_eq!(stat("Accuracy"), Some("90.00%"));
        assert_eq!(
            d.next_grade.as_deref(),
            Some("SS: 67 more Amazing or better (you had 180)")
        );
        // Without its course (a play staged with a combo given): none.
        let mut staged = r.clone();
        staged.course = None;
        assert_eq!(results_data(&info(&staged, &rules, &layout)).next_grade, None);
        for (failed, quit, auto) in [(true, false, false), (false, true, false), (false, false, true)] {
            let mut r = r.clone();
            r.failed = failed;
            r.quit = quit;
            let mut i = info(&r, &rules, &layout);
            i.autoplay = auto;
            assert_eq!(results_data(&i).next_grade, None);
        }
    }

    /// A DDI play made up from `spec`, every part of its results as the
    /// engine would make them: words of notes (`A` an Absolute, `1` an
    /// Amazing outside it, `2` to `5` the tiers below, `M` a miss), `x` a
    /// mine stepped on, `d` a hold let go (its one unit lost; `d3` its
    /// three), `h` a hold
    /// kept (one unit), `b` a Boo; `*n` repeats a word.
    fn ddi_play(spec: &str) -> Results {
        use ddi_engine::rules::ddi::{self, DdiResult, DdiScoreView, Lamp};
        use ddi_engine::rules::ddi_hint::{Breaker, Course};
        let mut r = results([0; 6]);
        let mut t = Tally::default();
        let mut course = Course::new();
        let (mut points, mut units) = (0i64, 0i64);
        for word in spec.split_whitespace() {
            let (what, n) = word.split_once('*').map_or((word, 1), |(w, n)| (w, n.parse().unwrap()));
            for _ in 0..n {
                let c = what.chars().next().unwrap();
                let tier = match c {
                    'A' | '1' => Some(Judgement::W1),
                    '2' => Some(Judgement::W2),
                    '3' => Some(Judgement::W3),
                    '4' => Some(Judgement::W4),
                    '5' => Some(Judgement::W5),
                    'M' => Some(Judgement::Miss),
                    _ => None,
                };
                if let Some(j) = tier {
                    t.taps[j.index()] += 1;
                    t.w0 += u32::from(c == 'A');
                    points += ddi::TAP_POINTS[j.index()];
                    if j <= Judgement::W3 {
                        course.continued();
                    } else {
                        course.broke(Breaker::Tap(j));
                    }
                    continue;
                }
                match c {
                    'x' => {
                        t.mine_hit += 1;
                        points += ddi::MINE_POINTS;
                        course.broke(Breaker::Mine);
                    }
                    'd' => {
                        let lost = what[1..].parse().unwrap_or(1);
                        t.let_go += 1;
                        units += i64::from(lost);
                        course.let_go(lost);
                    }
                    'h' => {
                        t.held += 1;
                        t.hold_units += 1;
                        units += 1;
                        points += ddi::UNIT_POINTS;
                    }
                    'b' => {
                        t.boo += 1;
                        points += ddi::BOO_POINTS;
                    }
                    _ => panic!("{c}"),
                }
            }
        }
        let taps = t.total_taps();
        let view = DdiScoreView::of(points, 50 * (i64::from(taps) + units), t.w0)
            .with_max(ddi::full_combo_points(taps))
            .with_combo(course.combo_part());
        r.tally = t;
        r.score = ScoreView {
            percent: Some(view.fraction()),
            ddi: Some(view),
            ..ScoreView::default()
        };
        r.grade = ddi::grade(&r.score, &t, false).into();
        r.ddi = Some(DdiResult {
            lamp: Lamp::of(&t, false, 0),
            sides: [[0, 0]; 6],
        });
        r.course = Some(course);
        r
    }

    /// The line under the grade a kind of step each (`next-hint-v1`), in
    /// English at both levels and in Japanese, the judgment words as the
    /// player's setting shows them; a battle's stage names shocks with
    /// its mines.
    #[test]
    fn the_next_letter_says_the_smallest_step_in_words() {
        use ddi_engine::rules::ddi::{self, DdiOptions};
        ddi_platform::storage::install(std::rc::Rc::new(
            ddi_platform::storage::MemoryStore::default(),
        ));
        let layout = single();
        let rules = ddi::ruleset(&DdiOptions::default());
        let boos = ddi::ruleset(&DdiOptions {
            boos: true,
            ..DdiOptions::default()
        });
        let line = |spec: &str, rules: &Ruleset| {
            results_data(&info(&ddi_play(spec), rules, &layout)).next_grade
        };
        ddi_l10n::set_advanced(false);
        // Each kind where it is the smallest step (the engine's own
        // examples, `rules::ddi_hint`'s tests).
        let cases = [
            ("A*40 1 2 A*40", "AD: every note Absolute (2 were not)"),
            ("A*91 d A*26", "AD: all Absolute, no other mistake (1 to fix)"),
            ("A*114 3 4 1 h 3", "SSS: a full combo and 1 more Glorious or better"),
            ("A*13 h 4 h A*51 2*49 3 1", "SS: a full combo and 22 more Amazing or better"),
            ("1 A*51 5 A*67", "SS: a full combo (it broke 1 time)"),
            ("A*88 x x A*30", "SS: 1 fewer mine stepped on (you had 2)"),
            ("A*15 d A*83 d A*16", "SSS: 1 fewer long note let go (you had 2)"),
            ("4 A*49 M A*52 1 d d3 2*10", "S: 1 Miss made Great (you had 1)"),
            ("x 4 A*71 4 A*48 x", "SS: 2 Good made Great (you had 2)"),
            ("2 2 A*84 3*14 A*26", "SS: 2 more Glorious or better (you had 112)"),
            ("A*24 2 A*86 d 3*6", "SSS: 7 more Amazing or better (you had 110)"),
            ("3 A A 3", "S: 1 more Absolute (you had 2)"),
        ];
        for (spec, want) in cases {
            assert_eq!(line(spec, &rules).as_deref(), Some(want), "{spec}");
        }
        let stray = "h A*116 5 h b";
        assert_eq!(
            line(stray, &boos).as_deref(),
            Some("SSS: 1 fewer stray press (you had 1)")
        );
        // In a battle's stage the mines are mines or shocks.
        let mut shocked = ddi_play("A*88 x x A*30");
        shocked.battle_mines = Some(ddi_engine::player::BattleMines { hit: 1, avoided: 3 });
        assert_eq!(
            results_data(&info(&shocked, &rules, &layout)).next_grade.as_deref(),
            Some("SS: 1 fewer mine or shock stepped on (you had 2)")
        );
        // Advanced: the genre's words.
        ddi_l10n::set_advanced(true);
        assert_eq!(
            line(stray, &boos).as_deref(),
            Some("SSS: 1 fewer Boo (you had 1)")
        );
        assert_eq!(
            line("A*15 d A*83 d A*16", &rules).as_deref(),
            Some("SSS: 1 fewer hold let go (you had 2)")
        );
        // Japanese (at the Basic level), with the judgment words in English (the default) and
        // then in the menus' language.
        use ddi_l10n::judgments::{Words, set_words};
        set_words(Words::English);
        ddi_l10n::force("ja");
        assert_eq!(
            line("1 A*51 5 A*67", &rules).as_deref(),
            Some("SS：フルコンボが必要（コンボが1回途切れた）")
        );
        assert_eq!(
            line("A*24 2 A*86 d 3*6", &rules).as_deref(),
            Some("SSS：Amazing以上があと7回必要（今回は110回）")
        );
        set_words(Words::Game);
        assert_eq!(
            line("A*24 2 A*86 d 3*6", &rules).as_deref(),
            Some("SSS：アメージング以上があと7回必要（今回は110回）")
        );
        ddi_l10n::set_advanced(false);
        assert_eq!(
            line("A*15 d A*83 d A*16", &rules).as_deref(),
            Some("SSS：離した長押しをあと1回減らす（今回は2回）")
        );
        ddi_l10n::set_advanced(true);
        ddi_l10n::unforce();
        ddi_l10n::choose(Some("en"));
    }

    /// Each of the next letter's lines fits its one line on a phone held
    /// upright (the results' column there is 366 pixels at 13: the
    /// narrowest it is drawn, the desktop's 400) at four-figure counts of
    /// notes and three-figure counts of breaks, mines, holds and Boos,
    /// the longest judgment words of each setting, in English at both
    /// levels and in Japanese.
    #[test]
    fn the_next_letters_lines_fit_one_line_on_a_phone() {
        use ddi_l10n::UiText as T;
        use ddi_l10n::judgments::{Words, set_words};
        let (n, m) = (1234, 999);
        let longest = |words: &[&str]| {
            words
                .iter()
                .copied()
                .max_by(|a, b| crate::look::mono_width(a, 13.0).total_cmp(&crate::look::mono_width(b, 13.0)))
                .unwrap()
                .to_string()
        };
        let mut widest = (0.0f32, String::new());
        for (lang, words) in [("en", Words::English), ("en", Words::In(ddi_l10n::find("ja").unwrap())), ("ja", Words::Game)] {
            ddi_l10n::force(lang);
            set_words(words);
            let rules = ddi_engine::rules::ddi::ruleset(&Default::default());
            let names = shown_names(&rules.names);
            let w0 = names.w0.as_ref().map_or(ddi_engine::rules::ddi::W0_WORD, |(inside, _)| inside.as_str());
            let word = w0.to_string();
            let aim = longest(&[names.name(Judgement::W1), names.name(Judgement::W2)]);
            let breaking = longest(&[
                names.name(Judgement::W4),
                names.name(Judgement::W5),
                names.name(Judgement::Miss),
            ]);
            let great = names.name(Judgement::W3).to_string();
            for advanced in [false, true] {
                ddi_l10n::set_advanced(advanced);
                let grade = || T::data("SSS");
                let lines = [
                    rm::ddi_next_more(grade(), n, T::data(&aim), n),
                    rm::ddi_next_more_top(grade(), n, T::data(&word), n),
                    rm::ddi_next_full_combo(grade(), n),
                    rm::ddi_next_full_combo_and(grade(), n, T::data(&aim)),
                    rm::ddi_next_fewer(grade(), m, T::data(&breaking), T::data(&great), m),
                    rm::ddi_next_mines(grade(), m, m),
                    rm::ddi_next_mines_shocks(grade(), m, m),
                    rm::ddi_next_dropped(grade(), m, m),
                    rm::ddi_next_boos(grade(), m, T::data("Boo"), T::data("Boos"), m),
                    rm::ddi_next_absolute(T::data("AD"), T::data(&word), n),
                    rm::ddi_next_absolute_all(T::data("AD"), T::data(&word), n),
                ];
                for line in lines {
                    let line = line.to_string();
                    let w = crate::look::mono_width(&line, 13.0);
                    if w > widest.0 {
                        widest = (w, line.clone());
                    }
                    assert!(w <= 366.0, "{w}: {line}");
                }
            }
        }
        println!("widest {widest:?}");
        set_words(Words::Game);
        ddi_l10n::set_advanced(true);
        ddi_l10n::unforce();
        ddi_l10n::choose(Some("en"));
    }

    /// The results' counted score, the text it shows on its way and the
    /// score's text, since 2026-11-30 from the engine's one place
    /// (`ScoreView::shown_number`, `CountForm::write`, `ScoreView::text`),
    /// as the results worked them out before: each old way, as it was,
    /// against the new over every form (negative percents, no notes, huge
    /// scores, money, another ruleset's percent, EX alone, nothing).
    #[test]
    fn the_results_count_and_write_the_score_as_before() {
        use super::super::data::{CountForm, Counted};
        use ddi_engine::rules::ddi::{self, DdiScoreView};
        use ddi_engine::rules::written_hundredths;
        fn counted(score: &ScoreView, percent: bool) -> Option<Counted> {
            let whole = |v: f64| Counted {
                value: v,
                form: CountForm::Whole,
                at_once: true,
            };
            let hundredths = |v: i64| Counted {
                value: ddi::shown_hundredths(v) as f64,
                form: CountForm::Hundredths,
                at_once: false,
            };
            match (&score.ddi, score.money, score.percent) {
                (Some(d), _, _) if percent => Some(hundredths(d.percent)),
                (Some(d), _, _) => Some(whole(d.score as f64)),
                (None, Some(m), _) => Some(whole(m as f64)),
                (None, None, Some(p)) => Some(Counted {
                    value: written_hundredths(p) as f64,
                    form: CountForm::Hundredths,
                    at_once: false,
                }),
                _ => None,
            }
        }
        fn text_at(c: &Counted, share: f64) -> String {
            let exact = c.value * share.clamp(0.0, 1.0);
            let (low, high) = (c.value.min(0.0), c.value.max(0.0));
            let v = (exact * (1.0 + 1e-12)).trunc().clamp(low, high) as i64;
            match c.form {
                CountForm::Whole => v.to_string(),
                CountForm::Hundredths => format!("{}%", ddi::hundredths_text(v)),
            }
        }
        fn score_text(score: &ScoreView, percent: bool) -> String {
            if let Some(d) = &score.ddi {
                return if percent {
                    format!("{}%", d.percent_text())
                } else {
                    d.score.to_string()
                };
            }
            match (score.money, score.percent) {
                (Some(m), _) => format!("{m}"),
                (None, Some(p)) => format!("{:.2}%", p * 100.0),
                _ => "—".into(),
            }
        }
        let mut scores = vec![
            ScoreView::default(),
            ScoreView {
                ex: Some(12),
                ..ScoreView::default()
            },
        ];
        let mut views = vec![DdiScoreView::of(0, 0, 0), DdiScoreView::of(-50, 100, 0)];
        for percent in [-20_000, -1, 0, 1, 7_500, 8_900, 9_100, 10_000, 10_001] {
            for score in [-1_000_000, 0, 7_060_123, 9_007_199_254_740_993, i64::MAX] {
                let mut d = DdiScoreView::of(0, 1000, 0);
                d.percent = percent;
                d.score = score;
                views.push(d);
            }
        }
        scores.extend(views.into_iter().map(|d| ScoreView {
            percent: Some(d.fraction()),
            ddi: Some(d),
            ..ScoreView::default()
        }));
        for money in [0, 999_999, 1_000_000, u64::MAX] {
            scores.push(ScoreView {
                money: Some(money),
                ..ScoreView::default()
            });
        }
        for p in [0.0, 0.000_05, 0.55004, 0.967_66, 0.999_95, 1.0, -0.01, f64::NAN, 1e300] {
            scores.push(ScoreView {
                percent: Some(p),
                ..ScoreView::default()
            });
        }
        let mut r = results([0, 0, 0, 0, 0, 0]);
        for score in scores {
            r.score = score;
            for percent in [false, true] {
                let (old, new) = (counted(&score, percent), counted_score(&score, percent));
                assert_eq!(old.map(|c| (c.value.to_bits(), c.form, c.at_once)), new.map(|c| (c.value.to_bits(), c.form, c.at_once)), "{score:?}");
                if let (Some(old), Some(new)) = (old, new) {
                    for share in [-0.5, 0.0, 0.25, 0.5, 0.75, 0.999, 1.0, 2.0] {
                        assert_eq!(new.text_at(share), text_at(&old, share), "{score:?} at {share}");
                    }
                }
                assert_eq!(score_text_as(&r, percent), score_text(&score, percent), "{score:?}");
            }
        }
    }

    /// Round AN: the grade revealed climbs the ruleset's own ladder from
    /// its worst (DDI's D to Absolute Dito, a bot's as a bot's; ITG's D
    /// to its four stars), the numbers' share at each grade its floor's
    /// over the play's percent; DDI's lines counted; nothing to reveal
    /// failed, quit or without a grade of the ladder.
    #[test]
    fn the_grade_revealed_climbs_the_ruleset_s_ladder() {
        use super::super::data::CountForm;
        use ddi_engine::rules::ddi::{self, DdiOptions, DdiResult, DdiScoreView, Lamp};
        use ddi_engine::rules::presets;
        ddi_platform::storage::install(std::rc::Rc::new(
            ddi_platform::storage::MemoryStore::default(),
        ));
        let layout = single();
        let rules = ddi::ruleset(&DdiOptions::default());
        let mut r = results([180, 100, 20, 0, 0, 0]);
        let max = ddi::full_combo_points(300);
        let view = DdiScoreView::of(13_500, 15_000, 0).with_max(max).with_combo(max);
        r.score = ScoreView {
            percent: Some(view.fraction()),
            ddi: Some(view),
            ..ScoreView::default()
        };
        r.grade = "S".into();
        r.ddi = Some(DdiResult {
            lamp: Lamp::FullCombo,
            sides: [[0, 0]; 6],
        });
        let d = results_data(&info(&r, &rules, &layout));
        let g = d.reveal.clone().unwrap();
        assert_eq!(
            g.ladder,
            ["D", "C", "B", "A", "S", "SS", "SSS", "Absolute Dito"]
        );
        assert_eq!(g.earned, 4);
        // 91.00 %: S's floor is 89.00 of it, A's 75.00.
        assert!((g.shares[4] - 0.89 / 0.91).abs() < 1e-9, "{:?}", g.shares);
        assert!((g.shares[3] - 0.75 / 0.91).abs() < 1e-9);
        assert_eq!((g.shares[0], g.shares[7]), (0.0, 1.0));
        // While S is up, the percent shows S's floor.
        let percent = g.stats.iter().flatten().find(|c| c.form == super::super::data::CountForm::Hundredths);
        assert_eq!(percent.map(|c| c.text_at(g.shares[4])).as_deref(), Some("89.00%"));
        assert_eq!(g.score.unwrap().text_at(1.0), d.score);
        // The score counts at once; the percent and the accuracy with the
        // wheel; the combo part at once.
        assert!(g.score.unwrap().at_once);
        let kinds: Vec<(CountForm, bool)> = g
            .stats
            .iter()
            .flatten()
            .map(|c| (c.form, c.at_once))
            .collect();
        assert_eq!(
            kinds,
            [
                (CountForm::Hundredths, false),
                (CountForm::Hundredths, false),
                (CountForm::Whole, true)
            ]
        );
        // Each counted line ends on what the results write.
        for (c, (_, v)) in g.stats.iter().zip(&d.stats) {
            if let Some(c) = c {
                assert_eq!(&c.text_at(1.0), v);
            }
        }
        // A bot's best is a bot's.
        let mut auto = info(&r, &rules, &layout);
        auto.autoplay = true;
        let bot = results_data(&auto).reveal.unwrap();
        assert_eq!(bot.ladder.last().map(String::as_str), Some("Absolute Bot"));
        // An autoplay graded as a bot as it played: its best, the bot's.
        let mut played = r.clone();
        played.grade = ddi::ABSOLUTE_BOT.into();
        let bot = results_data(&info(&played, &rules, &layout)).reveal.unwrap();
        assert_eq!(bot.ladder[bot.earned], "Absolute Bot");
        // None failed, quit, or without a grade of its ladder.
        for (failed, quit, grade) in [(true, false, "S"), (false, true, "S"), (false, false, "")] {
            let mut r = r.clone();
            r.failed = failed;
            r.quit = quit;
            r.grade = grade.into();
            assert_eq!(results_data(&info(&r, &rules, &layout)).reveal, None);
        }
        // ITG's ladder, worst first, to its four stars.
        let itg = presets::itg();
        let mut r = results([30, 4, 2, 1, 3, 5]);
        r.grade = "A".into();
        let g = results_data(&info(&r, &itg, &layout)).reveal.unwrap();
        assert_eq!(g.ladder.first().map(String::as_str), Some("D"));
        assert_eq!(g.ladder.last().map(String::as_str), Some("★★★★"));
        assert_eq!(g.ladder[g.earned], "A");
        assert_eq!(g.score.unwrap().text_at(1.0), "96.77%");
        // Another ruleset's percent stays with the wheel.
        assert!(!g.score.unwrap().at_once);
    }

    /// While a grade is up its number shows that grade's floor exactly,
    /// for every DDI percent from each floor up: never the floor less a
    /// hundredth, as `value × floor ÷ value` cut in floating point gave
    /// at 75.06 % ("74.99%" under A; review 2). The Accuracy line shows
    /// its value's share cut exactly (in whole numbers), never above it.
    #[test]
    fn a_grade_held_shows_its_floor_for_every_ddi_percent() {
        use ddi_engine::rules::ddi::{self, DdiOptions, DdiScoreView, GRADES, hundredths_text};
        let rules = ddi::ruleset(&DdiOptions::default());
        let shown = |h: i64| format!("{}%", hundredths_text(h));
        // Worst first, as the ladder: D's floor is 0.
        let floors: Vec<i64> = GRADES.iter().rev().map(|(_, min)| (*min).max(0)).collect();
        let mut r = results([180, 100, 20, 0, 0, 0]);
        let mut checked = 0;
        for v in 1..=10_000_i64 {
            let earned = floors.iter().rposition(|f| v >= *f).unwrap();
            let mut view = DdiScoreView::of(13_500, 15_000, 0);
            view.percent = v;
            r.grade = GRADES[GRADES.len() - 1 - earned].0.into();
            for accuracy in [v, (v - 37).max(0), (v + 113).min(10_000), 1, 10_000] {
                view.accuracy = accuracy;
                r.score = ScoreView {
                    percent: Some(view.fraction()),
                    ddi: Some(view),
                    ..ScoreView::default()
                };
                let g = grade_reveal(&r, &rules, false, true, 0, 3).unwrap();
                assert_eq!(g.earned, earned, "{v}");
                let (percent, acc) = (g.score.unwrap(), g.stats[1].unwrap());
                for (at, floor) in floors.iter().enumerate().take(earned + 1) {
                    let share = g.shares[at];
                    assert_eq!(percent.text_at(share), shown(*floor), "{v} at {at}");
                    assert_eq!(
                        acc.text_at(share),
                        shown(accuracy * floor / v),
                        "accuracy {accuracy} of {v} at {at}"
                    );
                    checked += 1;
                }
                assert_eq!(percent.text_at(1.0), shown(v));
                assert_eq!(acc.text_at(1.0), shown(accuracy));
            }
        }
        assert!(checked > 100_000);
    }

    /// Another ruleset's percent: where its grades read the percent shown
    /// (ITG), a grade held shows its floor; where they read another
    /// number (SM5's grade weights), the number held is never above the
    /// percent shown.
    #[test]
    fn a_grade_held_never_shows_more_than_the_percent_elsewhere() {
        use ddi_engine::rules::presets;
        let as_hundredths = |t: &str| -> i64 {
            t.trim_end_matches('%').replace('.', "").parse().unwrap()
        };
        let itg = presets::itg();
        let floors: Vec<f64> = itg.grades.tiers.iter().rev().map(|(_, m)| *m).collect();
        let mut r = results([30, 4, 2, 1, 3, 5]);
        for (earned, min) in floors.iter().enumerate() {
            for over in [0.0, 0.000_04, 0.000_05, 0.000_049, 0.000_051, 0.000_1, 0.003_33] {
                let p = (min + over).clamp(0.0, 1.0);
                if earned + 1 < floors.len() && p >= floors[earned + 1] {
                    continue;
                }
                r.grade = itg.grades.tiers[floors.len() - 1 - earned].0.clone();
                r.score = ScoreView {
                    percent: Some(p),
                    ..ScoreView::default()
                };
                let g = grade_reveal(&r, &itg, false, false, 0, 0).unwrap();
                let percent = g.score.unwrap();
                for (at, floor) in floors.iter().enumerate().take(earned + 1) {
                    let held = percent.text_at(g.shares[at]);
                    assert_eq!(
                        as_hundredths(&held),
                        (floor.max(0.0) * 10_000.0).round() as i64,
                        "{p} at {at}"
                    );
                }
            }
        }
        // SM5: the grades read their own weights.
        let sm5 = presets::sm5();
        let floors: Vec<f64> = sm5.grades.tiers.iter().rev().map(|(_, m)| *m).collect();
        for step in 0..=400 {
            let grade_percent = f64::from(step) / 400.0;
            let Some(earned) = floors.iter().rposition(|f| grade_percent >= *f) else {
                continue;
            };
            for percent in [grade_percent, grade_percent * 0.93, (grade_percent + 0.017).min(1.0)] {
                r.grade = sm5.grades.tiers[floors.len() - 1 - earned].0.clone();
                r.score = ScoreView {
                    percent: Some(percent),
                    grade_percent: Some(grade_percent),
                    ..ScoreView::default()
                };
                let Some(g) = grade_reveal(&r, &sm5, false, false, 0, 0) else {
                    continue;
                };
                let counted = g.score.unwrap();
                let value = as_hundredths(&counted.text_at(1.0));
                for share in &g.shares {
                    let held = as_hundredths(&counted.text_at(*share));
                    assert!((0..=value).contains(&held), "{held} of {value}");
                }
            }
        }
    }

    #[test]
    fn a_ddi_play_shows_both_words_its_sides_and_its_two_scores() {
        use ddi_engine::rules::ddi::{self, DdiOptions, DdiResult, DdiScoreView, Lamp};
        ddi_platform::storage::install(std::rc::Rc::new(
            ddi_platform::storage::MemoryStore::default(),
        ));
        let layout = single();
        let rules = ddi::ruleset(&DdiOptions::default());
        let mut r = results([30, 4, 2, 1, 0, 1]);
        r.tally.w0 = 20;
        r.fast = 6;
        r.slow = 11;
        r.grade = "S".into();
        r.score = ScoreView {
            percent: Some(0.9512),
            ddi: Some(DdiScoreView::of(1902, 2000, 20).with_combo(45_000)),
            ..ScoreView::default()
        };
        r.ddi = Some(DdiResult {
            lamp: Lamp::Clear,
            sides: [[4, 6], [1, 3], [1, 1], [0, 1], [0, 0], [0, 0]],
        });
        let d = results_data(&info(&r, &rules, &layout));
        assert_eq!(
            names(&d),
            [
                "Absolute",
                "Awesome / Amazing",
                "Fantastic / Glorious",
                "Nice / Great",
                "OK / Good",
                "Too early / Too late",
                "Miss"
            ]
        );
        let counts: Vec<(u32, Option<[u32; 2]>)> =
            d.judgements.iter().map(|j| (j.count, j.sides)).collect();
        assert_eq!(
            counts,
            [
                (20, None),
                (10, Some([4, 6])),
                (4, Some([1, 3])),
                (2, Some([1, 1])),
                (1, Some([0, 1])),
                (0, Some([0, 0])),
                (1, None)
            ]
        );
        let stat = |d: &ResultsData, label: &str| {
            d.stats
                .iter()
                .find(|(l, _)| l == label)
                .map(|(_, v)| v.clone())
        };
        assert_eq!(stat(&d, "Held / Dropped").as_deref(), Some("3 / 1"));
        assert_eq!(stat(&d, "Early / late").as_deref(), Some("6 / 11"));
        assert_eq!(stat(&d, "Fast / slow"), None);
        // Boos off: not counted, not shown, no row.
        assert_eq!(stat(&d, "Boos"), None);
        assert!(!names(&d).contains(&"Boos"));
        assert_eq!(stat(&d, "Stray presses"), None);
        // The score, 951,000 of the ratio, 190,220 of the absolute
        // score and 45,000 of the combo part, with the percent and the
        // combo part beside it; no line for the absolute.
        assert_eq!(d.score, "1186220");
        assert_eq!(stat(&d, "Percent").as_deref(), Some("95.10%"));
        assert_eq!(stat(&d, "Accuracy").as_deref(), Some("95.10%"));
        assert_eq!(stat(&d, "Combo score").as_deref(), Some("45000"));
        assert_eq!(stat(&d, "Absolute score"), None);
        assert_eq!(stat(&d, "Score"), None);
        assert_eq!(d.grade, "S");
        assert_eq!(d.lamp, None);
        assert!(d.line.ends_with("· DDI"), "{}", d.line);
        // Shown as the percent: the score beside it.
        let mut settings = Settings::default();
        settings.ddi_score = crate::state::settings::ScoreDisplay::Percent;
        settings.save();
        let d = results_data(&info(&r, &rules, &layout));
        assert_eq!(d.score, "95.10%");
        assert_eq!(stat(&d, "Score").as_deref(), Some("1186220"));
        assert_eq!(stat(&d, "Percent"), None);
        assert_eq!(stat(&d, "Combo score").as_deref(), Some("45000"));
        Settings::default().save();
        // Boos on: counted by their word; the options on the mods line.
        let boos = ddi::ruleset(&DdiOptions {
            difficulty: ddi::Difficulty::Hard,
            boos: true,
            practice: true,
        });
        r.tally.boo = 2;
        r.gauge_failed_at = Some(95.0);
        r.failed = true;
        let d = results_data(&info(&r, &boos, &layout));
        // Boos a row of its own among the judgments, last, in the Boo's
        // color (2026-11-13); not among the other counts.
        let last = d.judgements.last().unwrap();
        assert_eq!(
            (last.name.as_str(), last.count, last.color.as_str(), last.sides),
            ("Boos", 2, "Judgement.Boo", None)
        );
        assert_eq!(d.judgements.len(), 8);
        assert_eq!(stat(&d, "Boos"), None);
        // In the player's language with the rest, the holds' words too.
        assert!(ddi_l10n::force("ja"));
        let ja = results_data(&info(&r, &boos, &layout));
        ddi_l10n::unforce();
        ddi_l10n::choose(Some("en"));
        assert_eq!(ja.judgements.last().unwrap().name, "ブー");
        assert!(ja.stats.iter().any(|(l, v)| l == "キープ / ドロップ" && v == "3 / 1"), "{:?}", ja.stats);
        assert!(d.mods.ends_with("hard timing · Boos · practice"), "{}", d.mods);
        assert_eq!(
            d.notes,
            ["Failed at 1:35: the life emptied, and the play went on (Practice)."]
        );
        // The lamp by its name; an autoplayed record's Absolute Dito is
        // the bot's.
        r.failed = false;
        r.gauge_failed_at = None;
        r.tally.boo = 0;
        r.grade = ddi::ABSOLUTE_DITO.into();
        r.ddi.as_mut().unwrap().lamp = Lamp::GloriousFlag;
        let d = results_data(&info(&r, &rules, &layout));
        assert_eq!(d.lamp.as_deref(), Some("GLORIOUS FLAG"));
        assert_eq!(d.grade, "Absolute Dito");
        let auto = PlayInfo {
            autoplay: true,
            ..info(&r, &rules, &layout)
        };
        assert_eq!(results_data(&auto).grade, "Absolute Bot");
        // The other rulesets keep Fast and Slow.
        let itg = presets::itg();
        r.ddi = None;
        r.score.ddi = None;
        let d = results_data(&info(&r, &itg, &layout));
        assert_eq!(stat(&d, "Fast / slow").as_deref(), Some("6 / 11"));
        assert_eq!(stat(&d, "Early / late"), None);
    }

    #[test]
    fn each_ruleset_names_its_tiers_and_holds() {
        let r = results([10, 2, 1, 0, 0, 1]);
        let layout = single();
        let itg = presets::itg();
        let d = results_data(&info(&r, &itg, &layout));
        assert_eq!(
            names(&d),
            [
                "Fantastic",
                "Excellent",
                "Great",
                "Decent",
                "Way Off",
                "Miss"
            ]
        );
        assert_eq!(d.stats[0], ("Held / Let Go".into(), "3 / 1".into()));
        assert_eq!(d.line, format!("Hard 13 · Single · {}", itg.name));
        let sm5 = presets::sm5();
        let d = results_data(&info(&r, &sm5, &layout));
        assert_eq!(
            names(&d),
            ["Flawless", "Perfect", "Great", "Good", "Boo", "Miss"]
        );
        assert_eq!(d.stats[0].0, "OK / NG");
        // DDR A and Dancing☆Onigiri have no fifth tier.
        let ddr = presets::ddr_a();
        let d = results_data(&info(&r, &ddr, &layout));
        assert_eq!(names(&d), ["Marvelous", "Perfect", "Great", "Good", "Miss"]);
        assert_eq!(d.stats[0].0, "O.K. / N.G.");
        // DDR X: SuperNOVA to X's Almost, and Boo for a miss; no DANGER
        // line on its bar.
        let x = presets::ddr_x();
        let d = results_data(&info(&r, &x, &layout));
        assert_eq!(
            names(&d),
            ["Marvelous", "Perfect", "Great", "Good", "Almost", "Boo"]
        );
        assert_eq!(d.danger, None);
        let danoni = presets::danoni();
        let d = results_data(&info(&r, &danoni, &layout));
        assert_eq!(names(&d), ["Perfect", "Great", "Good", "Bad", "Miss"]);
        // Colors follow the tier, not the row.
        assert_eq!(d.judgements[4].color, "Judgement.Miss");
        // Windows for the histogram, as the ruleset scales them.
        let d = results_data(&info(&r, &itg, &layout));
        assert_eq!(d.windows.len(), 5);
        // 21.5 ms and StepMania's TimingWindowAdd of 1.5.
        assert!(
            (d.windows[0].late - 23.0).abs() < 0.01,
            "{:?}",
            d.windows[0]
        );
        assert_eq!(d.panel_sets[d.panel_set].name, "Overview");
        assert_eq!(d.danger, itg.gauge.danger_line());
    }

    #[test]
    fn stats_say_only_what_happened() {
        let mut r = results([10, 0, 0, 0, 0, 0]);
        let layout = single();
        let itg = presets::itg();
        let labels = |d: &ResultsData| d.stats.iter().map(|s| s.0.clone()).collect::<Vec<_>>();
        let d = results_data(&info(&r, &itg, &layout));
        assert!(!labels(&d).iter().any(|l| l.starts_with("Hold ticks")));
        assert!(!labels(&d).iter().any(|l| l == "Stray presses"));
        assert_eq!(d.stats.last().unwrap().1, "−2.1 ms (σ 9.8)");
        r.tally.checkpoint_hit = 7;
        r.tally.checkpoint_miss = 1;
        r.tally.boo = 3;
        let d = results_data(&info(&r, &itg, &layout));
        assert!(
            d.stats
                .contains(&("Ticks hit / missed".into(), "7 / 1".into()))
        );
        assert!(d.stats.contains(&("Stray presses".into(), "3".into())));
        assert!(d.stats.contains(&("Fast / slow".into(), "4 / 5".into())));
    }

    /// At the Basic level (Show advanced options Off; plan
    /// `ui-levels`, stage 2) the results show the average timing in
    /// words without its spread, and the song's timing editor only where
    /// the song has an offset or this play suggests one 15 ms or more
    /// away; at Advanced all of it, as before. Every panel shows at both
    /// levels (since 2026-11-29: without them the screen looked empty).
    #[test]
    fn basic_results_show_every_panel_in_plain_words() {
        let mut r = results([10, 0, 0, 0, 0, 0]);
        let layout = single();
        let itg = presets::itg();
        let advanced = results_data(&info(&r, &itg, &layout));
        assert_eq!(
            advanced.panels(),
            [PanelKind::Timing, PanelKind::Life, PanelKind::Offsets, PanelKind::Beats]
        );
        assert_eq!(advanced.stats.last().unwrap(), &("Mean offset".into(), "−2.1 ms (σ 9.8)".into()));
        assert!(advanced.offset.is_some());
        let basic = ddi_l10n::at_level(false, || results_data(&info(&r, &itg, &layout)));
        assert_eq!(basic.panels(), advanced.panels(), "all the graphs at both levels");
        assert_eq!(basic.stats.last().unwrap(), &("Average timing".into(), "2.1 ms early".into()));
        assert!(basic.offset.is_none(), "no offset, a small suggestion");
        // Late, on time; an offset set, a large suggestion.
        r.mean_delta = 0.0184;
        r.hits = 200;
        let basic = ddi_l10n::at_level(false, || results_data(&info(&r, &itg, &layout)));
        assert_eq!(basic.stats.last().unwrap().1, "18.4 ms late");
        assert!(basic.offset.is_some(), "a suggestion 18 ms away");
        r.mean_delta = 0.00004;
        let basic = ddi_l10n::at_level(false, || results_data(&info(&r, &itg, &layout)));
        assert_eq!(basic.stats.last().unwrap().1, "on time");
        assert!(basic.offset.is_none());
        let set = PlayInfo {
            offset: Some((0.01, 0.01)),
            ..info(&r, &itg, &layout)
        };
        assert!(ddi_l10n::at_level(false, || results_data(&set)).offset.is_some());
    }

    #[test]
    fn scores_lamps_and_failing() {
        let mut r = results([10, 0, 0, 0, 0, 0]);
        let layout = single();
        let itg = presets::itg();
        let d = results_data(&info(&r, &itg, &layout));
        assert_eq!(d.score, "96.77%");
        assert_eq!(d.ex, None);
        assert_eq!(d.lamp, None);
        assert!(!d.failed);
        r.score = ScoreView {
            money: Some(987_650),
            ex: Some(1234),
            max_ex: Some(1400),
            ..ScoreView::default()
        };
        r.full_combo = FullCombo::PerfectFC;
        r.failed = true;
        let d = results_data(&info(&r, &itg, &layout));
        assert_eq!(d.score, "987650");
        assert_eq!(d.ex.as_deref(), Some("EX 1234 / 1400"));
        assert_eq!(d.lamp.as_deref(), Some("PERFECT FULL COMBO"));
        assert!(d.failed);
        r.assist = true;
        assert_eq!(lamp(&r).as_deref(), Some("PERFECT FULL COMBO · ASSIST"));
        r.full_combo = FullCombo::None;
        assert_eq!(lamp(&r).as_deref(), Some("ASSIST"));
        r.score = ScoreView::default();
        assert_eq!(score_text(&r), "—");
    }

    #[test]
    fn counts_from_the_tally_panels_from_the_timeline() {
        // DDR A counts a jump once; the timeline keeps both notes.
        let mut r = results([1, 0, 0, 0, 0, 1]);
        let tap = |time: f32, lane: u8, j: Judgement, delta: f64| Judged {
            time,
            lane,
            kind: JudgeEventKind::Tap(j, delta),
            beat: Some(ddi_chart::Quantization::N8),
        };
        r.timeline = vec![
            tap(1.0, 0, Judgement::W1, -0.004),
            tap(1.0, 3, Judgement::W1, 0.006),
            tap(2.0, 1, Judgement::Miss, 0.2),
            Judged {
                time: 3.0,
                lane: 2,
                kind: JudgeEventKind::Held,
                beat: Some(ddi_chart::Quantization::N4),
            },
        ];
        let layout = single();
        let ddr = presets::ddr_a();
        let d = results_data(&info(&r, &ddr, &layout));
        assert_eq!(d.judgements[0].count, 1);
        assert_eq!(d.hits.len(), 3);
        assert_eq!(d.hits[1].lane, 3);
        assert!((d.hits[0].offset.unwrap() + 4.0).abs() < 1e-3);
        assert_eq!(d.hits[2].offset, None);
        assert_eq!(d.hits[2].beat, Some(ddi_chart::Quantization::N8));
        assert_eq!(d.life, [(0.0, 0.5), (10.0, 0.6)]);
    }

    #[test]
    fn lanes_of_every_layout() {
        let lanes = |id: &str| lanes(&Layout::builtin(id).unwrap());
        let single = lanes("dance-single");
        assert_eq!(single.len(), 4);
        assert_eq!(single[0].symbol, "←");
        assert_eq!(single[3].symbol, "→");
        assert_eq!(lanes("pump-single").len(), 5);
        assert_eq!(lanes("pump-single")[2].symbol, "■");
        assert_eq!(lanes("dance-double").len(), 8);
        assert_eq!(lanes("pump-double").len(), 10);
        assert_eq!(lanes("danoni-7").len(), 7);
        assert!(lanes("pump-single").iter().all(|l| !l.label.is_empty()));
    }

    #[test]
    fn the_offset_offered_builds_on_what_was_played() {
        let r = results([10, 0, 0, 0, 0, 0]);
        // −2.1 ms over a play at +5 ms: +2.9 ms (rounded to +3).
        assert_eq!(suggested_offset(&r, 0.005), Some(0.003));
        // Too few hits.
        let mut few = r.clone();
        few.hits = 5;
        assert_eq!(suggested_offset(&few, 0.0), None);
        // Less than 2 ms off: not worth it.
        let mut close = r.clone();
        close.mean_delta = 0.001;
        assert_eq!(suggested_offset(&close, 0.0), None);
    }

    #[test]
    fn an_autoplayed_play_says_so() {
        let rules = ddi_engine::rules::presets::itg();
        let layout = single();
        let r = results([10, 0, 0, 0, 0, 0]);
        let mut p = info(&r, &rules, &layout);
        p.autoplay = true;
        let d = results_data(&p);
        assert_eq!(d.lamp.as_deref(), Some("AUTOPLAY"));
        assert!(d.line.ends_with("· AUTOPLAY"), "{}", d.line);
        assert!(d.notes[0].starts_with("Autoplay"));
        let mut assisted = r.clone();
        assisted.assist = true;
        let mut p = info(&assisted, &rules, &layout);
        p.autoplay = true;
        assert_eq!(results_data(&p).lamp.as_deref(), Some("AUTOPLAY · ASSIST"));
    }

    #[test]
    fn fa_plus_shows_blue_and_white_fantastics_and_its_ex() {
        let rules = ddi_engine::rules::presets::itg_fa_plus();
        let layout = single();
        let mut r = results([10, 2, 0, 0, 0, 1]);
        r.tally.w0 = 7;
        r.score.ex_percent = Some(0.9107);
        let d = results_data(&info(&r, &rules, &layout));
        let rows: Vec<(&str, u32, &str)> = d
            .judgements
            .iter()
            .map(|j| (j.name.as_str(), j.count, j.color.as_str()))
            .collect();
        assert_eq!(
            rows[..3],
            [
                ("Blue Fantastic", 7, "Judgement.W1"),
                ("White Fantastic", 3, "Judgement.W1White"),
                ("Excellent", 2, "Judgement.W2"),
            ]
        );
        assert_eq!(d.ex.as_deref(), Some("EX 91.07%"));
        // The timing panel's bands: blue within 15 ms, white to 23.
        let bands: Vec<(i32, &str)> = d.windows[..2]
            .iter()
            .map(|w| ((w.late * 10.0).round() as i32, w.color.as_str()))
            .collect();
        assert_eq!(bands, [(150, "Judgement.W1"), (230, "Judgement.W1White")]);
        assert!(d.line.contains("ITG FA+ (Simply Love)"), "{}", d.line);
        // ITG has no split.
        let itg = ddi_engine::rules::presets::itg();
        let d = results_data(&info(&r, &itg, &layout));
        assert_eq!(d.judgements[0].name, "Fantastic");
        assert_eq!(d.judgements[0].count, 10);
    }

    #[test]
    fn the_fail_type_shows_where_it_changed_the_outcome() {
        use ddi_engine::rules::{FailType, StepManiaOptions};
        let layout = single();
        let rules = |fail| {
            ddi_engine::rules::presets::itg().with_stepmania(&StepManiaOptions {
                fail,
                life: 6,
                judge: 9,
                ..Default::default()
            })
        };
        let mut r = results([10, 0, 0, 0, 0, 0]);
        // The bar never emptied: nothing to say, the options in the mods.
        let off = rules(FailType::Off);
        let d = results_data(&info(&r, &off, &layout));
        assert!(d.notes.is_empty(), "{:?}", d.notes);
        assert!(
            d.mods.ends_with("· fail off · life 6 · judge Justice"),
            "{}",
            d.mods
        );
        r.gauge_failed_at = Some(83.4);
        let note = |rules: &Ruleset, r: &Results| results_data(&info(r, rules, &layout)).notes;
        assert_eq!(
            note(&off, &r),
            vec!["The life bar emptied at 1:23: not failed (fail off).".to_string()]
        );
        assert!(note(&rules(FailType::Immediate), &r).is_empty());
        assert!(note(&rules(FailType::EndOfSong), &r)[0].contains("came back"));
        r.failed = true;
        assert!(note(&rules(FailType::EndOfSong), &r)[0].starts_with("Failed at the end"));
        assert!(note(&rules(FailType::ImmediateContinue), &r)[0].starts_with("Failed at 1:23"));
    }

    #[test]
    fn ddr_a_shows_its_gauge_flare_and_life4_lamps() {
        use ddi_engine::rules::StepManiaOptions;
        use ddi_engine::rules::ddr::{DdrClear, DdrGauge};
        let layout = single();
        let flare = presets::ddr_a().with_stepmania(&StepManiaOptions {
            gauge: DdrGauge::Flare(7),
            ..StepManiaOptions::default()
        });
        let mut r = results([10, 2, 1, 0, 0, 0]);
        r.full_combo = FullCombo::GreatFC;
        r.ddr = Some(DdrClear {
            gauge: DdrGauge::Flare(7),
            flare: Some(7),
            points: Some(944),
        });
        let d = results_data(&info(&r, &flare, &layout));
        assert!(
            d.stats
                .contains(&("Flare skill".into(), "FLARE VII · 944 points".into())),
            "{:?}",
            d.stats
        );
        assert!(d.mods.ends_with("FLARE VII"), "{}", d.mods);
        assert_eq!(d.lamp.as_deref(), Some("GREAT FULL COMBO"));
        // Under NORMAL, the points alone; failed, nothing.
        r.ddr = Some(DdrClear {
            gauge: DdrGauge::Normal,
            flare: Some(0),
            points: Some(665),
        });
        assert_eq!(flare_stat(&r).unwrap().1, "665 points");
        r.ddr = Some(DdrClear {
            gauge: DdrGauge::Flare(9),
            flare: None,
            points: None,
        });
        assert_eq!(flare_stat(&r), None);
        // A LIFE4 clear, and a perfect full combo of 2 Perfects: single
        // digit perfects (DDR A's rules only).
        let mut r = results([10, 2, 1, 0, 0, 1]);
        r.ddr = Some(DdrClear {
            gauge: DdrGauge::Life4,
            flare: Some(0),
            points: None,
        });
        assert_eq!(Lamp::of(&r), Lamp::Life4Clear);
        assert_eq!(lamp(&r).as_deref(), Some("LIFE4 CLEAR"));
        let mut r = results([10, 2, 0, 0, 0, 0]);
        r.full_combo = FullCombo::PerfectFC;
        r.ddr = Some(DdrClear::default());
        assert_eq!(lamp(&r).as_deref(), Some("SINGLE DIGIT PERFECTS"));
        r.tally.taps[1] = 10;
        assert_eq!(lamp(&r).as_deref(), Some("PERFECT FULL COMBO"));
        r.tally.taps[1] = 2;
        r.ddr = None;
        assert_eq!(Lamp::of(&r), Lamp::PerfectFullCombo);
        // Failed: the lamp kept is FAILED, the full combo still shown.
        r.failed = true;
        assert_eq!(Lamp::of(&r), Lamp::Failed);
        assert_eq!(lamp(&r).as_deref(), Some("PERFECT FULL COMBO"));
    }

    #[test]
    fn ffr_shows_its_totals_and_flags_and_no_grade() {
        use ddi_engine::rules::ffr::{FfrResult, Flag};
        let layout = single();
        let ffr = presets::ffr();
        // 19 Amazings and a Good, two stray presses, a full combo.
        let mut r = results([19, 0, 1, 0, 0, 0]);
        r.tally.boo = 2;
        r.max_combo = 20;
        r.grade = String::new();
        r.score.money = Some(19 * 50 + 25 - 10);
        r.ffr = Some(FfrResult::of(&r.tally, r.max_combo, 20));
        let d = results_data(&info(&r, &ffr, &layout));
        assert_eq!(d.grade, "");
        assert_eq!(d.score, "965");
        let stat = |name: &str| {
            d.stats
                .iter()
                .find(|(n, _)| n == name)
                .map(|(_, v)| v.clone())
        };
        assert_eq!(stat("Raw goods").as_deref(), Some("1.4"));
        assert_eq!(
            stat("Total score").as_deref(),
            Some(&*(19 * 500 + 250 + 20 * 1000 - 30 + 965).to_string())
        );
        assert_eq!(stat("Stray presses").as_deref(), Some("2"));
        // Nothing of holds or mines: FFR's rules play taps only.
        assert!(stat("Mines hit").is_none(), "{:?}", d.stats);
        assert!(
            !d.stats
                .iter()
                .any(|(n, _)| n.contains('/') && n != "Fast / slow")
        );
        // Its judgements by their names, no fifth tier.
        let names: Vec<_> = d.judgements.iter().map(|j| j.name.as_str()).collect();
        assert_eq!(names, ["Amazing", "Perfect", "Good", "Average", "Miss"]);
        assert_eq!(Lamp::of(&r), Lamp::SingleDigitGoods);
        assert_eq!(lamp(&r).as_deref(), Some("SINGLE DIGIT GOODS"));
        // The flags, R^3's song icons, in its order.
        for (flag, lamp_now) in [
            (Flag::Pass, Lamp::Clear),
            (Flag::FullCombo, Lamp::FullCombo),
            (Flag::Blackflag, Lamp::Blackflag),
            (Flag::Aaa, Lamp::Aaa),
        ] {
            r.ffr = Some(FfrResult {
                flag,
                ..r.ffr.unwrap()
            });
            assert_eq!(Lamp::of(&r), lamp_now);
        }
        assert!(Lamp::Aaa > Lamp::Booflag && Lamp::SingleDigitGoods > Lamp::FullCombo);
        assert_eq!(Lamp::Blackflag.names(), ("Blackflag", "BLACKFLAG"));
        // A play stopped by an empty life: failed, as R^3's unfinished.
        r.failed = true;
        assert_eq!(Lamp::of(&r), Lamp::Failed);
    }

    #[test]
    fn the_results_say_the_lane_covers_as_the_play_ended() {
        use ddi_engine::cover::{CoverMode, LaneCover};
        let layout = single();
        let itg = ddi_engine::rules::presets::itg();
        let mut r = results([10, 0, 0, 0, 0, 0]);
        assert_eq!(results_data(&info(&r, &itg, &layout)).mods, "×2.5");
        r.cover = LaneCover {
            mode: CoverMode::Hidden,
            sudden: 10,
            hidden: 35,
        };
        assert_eq!(
            results_data(&info(&r, &itg, &layout)).mods,
            "×2.5 · hidden+ 35%"
        );
    }
}
