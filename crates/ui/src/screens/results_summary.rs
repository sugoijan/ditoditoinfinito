//! A kept play's results from its summary alone (round DW): its song is
//! no longer in the library, or its chart changed since, so nothing can
//! be judged again; the play history opens what its summary kept (the
//! grade, the score or percent as the Score display shows it, the
//! judgments' counts, the combo and the other numbers kept, when it was
//! played, the song's and the chart's names as the history knows them),
//! with one quiet line of why, and no graphs, tabs, replay or Again, its
//! one button Back ([`ResultsKind::Summary`]). Nothing is stored or judged again; a
//! number the summary does not keep is left out (DDI's early and late
//! counts a tier, a failed play's full combo's kind, DDR A's flare skill,
//! FFR's totals).

use ddi_engine::rules::RulesetKey;
use ddi_engine::Ruleset;
use ddi_l10n::UiText;
use ddi_l10n::msg::{history as hm, results as rm};

use crate::state::history::list::{SummaryShown, SummaryWhy};
use crate::state::settings::Settings;

use super::data::{ResultsData, ResultsKind, SongEntry};
use super::play::{
    ASSIST_MARK, AUTOPLAY_MARK, ddi_score_stats, ex_text, judgement_counts, ruleset_summary,
    shown_names, tally_stats, timing_stats,
};

/// The ruleset `key` names, built for no chart
/// ([`RulesetKey::build_for`]): its names, windows and stray presses,
/// which is all a summary's results read of it (a chart changes only how
/// holds are judged and Dancing☆Onigiri's gauge).
pub fn ruleset_of(key: &RulesetKey) -> Ruleset {
    key.build_for(None)
}

/// The results' data of the kept play `s`: its song's `title` and
/// `artist`, its `chart` as the history names it ("Single · HARD 9";
/// empty where nothing names it).
pub fn summary_data(s: &SummaryShown, title: &str, artist: &str, chart: &str) -> ResultsData {
    let ruleset = ruleset_of(&s.ruleset);
    let shown = shown_names(&ruleset.names);
    let names = &*shown;
    let w = &s.worked;
    let is_ddi = ruleset.is_ddi();
    // DDI's own play: its tiers by both their words (their early and late
    // counts not kept), its Boos a row.
    let ddi_play = is_ddi && w.score.ddi.is_some();
    let judgements = judgement_counts(&ruleset, names, &w.tally, ddi_play.then_some(None));
    let mut stats = tally_stats(&ruleset, names, &w.tally, ddi_play);
    stats.push((rm::max_combo().into(), w.max_combo.to_string()));
    let percent = is_ddi && Settings::cached().ddi_percent();
    stats.extend(ddi_score_stats(&w.score, percent));
    stats.extend(timing_stats(is_ddi, w.fast, w.slow, w.mean, w.stddev));
    let why = match s.why {
        SummaryWhy::Gone => hm::summary_gone(),
        SummaryWhy::ChartChanged => hm::summary_chart_changed(),
    };
    let mut notes = vec![why.into(), rm::played_at(s.when.clone()).into()];
    if s.autoplay {
        notes.push(rm::note_autoplay().into());
    }
    // The chart, the ruleset by its name and the autoplay's mark, as a
    // play's results write them.
    let mut line: Vec<String> = Vec::new();
    if !chart.is_empty() {
        line.push(chart.to_string());
    }
    line.push(UiText::data(&ruleset.name).into());
    if s.autoplay {
        line.push(UiText::data(AUTOPLAY_MARK).into());
    }
    // The game's marks, the same in every language.
    let lamp = match (s.autoplay, w.lamp.label(), w.assist) {
        (true, _, true) => Some(format!("{AUTOPLAY_MARK} · {ASSIST_MARK}")),
        (true, _, false) => Some(AUTOPLAY_MARK.to_string()),
        (false, None, false) => None,
        (false, None, true) => Some(ASSIST_MARK.to_string()),
        (false, Some(fc), true) => Some(format!("{fc} · {ASSIST_MARK}")),
        (false, Some(fc), false) => Some(fc.to_string()),
    };
    ResultsData {
        song: SongEntry {
            title: title.to_string(),
            artist: artist.to_string(),
            ..SongEntry::default()
        },
        line: line.join(" · "),
        mods: ruleset_summary(&s.ruleset).join(" · "),
        grade: w.grade.clone(),
        score: w.score.text(percent).unwrap_or_else(|| "—".into()),
        ex: ex_text(&w.score),
        failed: w.failed,
        quit: s.quit,
        lamp: lamp.map(|l| UiText::data(l).into()),
        judgements,
        stats,
        notes,
        kind: ResultsKind::Summary,
        ..ResultsData::default()
    }
}

#[cfg(test)]
mod tests {
    use ddi_chart::Layout;
    use ddi_engine::rules::presets;

    use super::*;
    use crate::screens::play::{PlayInfo, results_data};
    use crate::state::history::Worked;
    use crate::state::history::tests::{ddi_key, play, song};

    /// A summary of `results` under `rules`, its song gone.
    fn shown(rules: &RulesetKey, worked: Worked) -> SummaryShown {
        SummaryShown {
            worked,
            ruleset: rules.clone(),
            autoplay: false,
            quit: false,
            when: "2026-12-09 14:50".into(),
            why: SummaryWhy::Gone,
        }
    }

    /// The ruleset a summary's results read, for every key a play may
    /// have kept (every preset, an id no preset has, each hold style,
    /// Dancing☆Onigiri with and without its options, DDI's options, the
    /// StepMania options): as it was built here before it was the
    /// engine's (`RulesetKey::build_for` with no chart), field by field.
    #[test]
    fn a_summarys_ruleset_is_built_as_before_for_every_key() {
        use ddi_engine::rules::presets::HoldStyle;
        use ddi_engine::rules::{StepManiaOptions, danoni, ddi};
        // `ruleset_of` as it was (round DW).
        fn before(key: &RulesetKey) -> Ruleset {
            match key.id.as_str() {
                "danoni" => match &key.danoni {
                    Some(options) => danoni::ruleset(None, options),
                    None => presets::danoni(),
                },
                "calibration" => presets::calibration(),
                ddi::ID => ddi::ruleset(&key.ddi.unwrap_or_default()),
                id => presets::by_id(id)
                    .unwrap_or_else(presets::itg)
                    .with_stepmania(&key.stepmania),
            }
        }
        let stepmania = StepManiaOptions {
            judge: 7,
            life: 2,
            ..StepManiaOptions::default()
        };
        let mut keys = Vec::new();
        for id in [
            "ddi",
            "itg",
            "itg-fa+",
            "sm5",
            "ddr-a",
            "ddr-x",
            "ddr-extreme",
            "ffr",
            "calibration",
            "danoni",
            "no-such-rules",
        ] {
            for holds in [HoldStyle::ByGame, HoldStyle::Dance, HoldStyle::Ticked] {
                for stepmania in [StepManiaOptions::default(), stepmania] {
                    keys.push(RulesetKey {
                        id: id.into(),
                        holds,
                        danoni: None,
                        stepmania,
                        ddi: None,
                    });
                }
            }
        }
        for range in danoni::JudgeRange::ALL {
            keys.push(RulesetKey {
                id: "danoni".into(),
                holds: HoldStyle::Dance,
                danoni: Some(danoni::DanoniOptions {
                    gauge: Some("Hard".into()),
                    range,
                    excessive: Some(true),
                }),
                stepmania: StepManiaOptions::default(),
                ddi: None,
            });
        }
        for difficulty in ddi::Difficulty::ALL {
            for (boos, practice) in [(false, false), (true, false), (false, true)] {
                keys.push(RulesetKey {
                    ddi: Some(ddi::DdiOptions {
                        difficulty,
                        boos,
                        practice,
                    }),
                    ..ddi_key()
                });
            }
        }
        for key in &keys {
            let (a, b) = (before(key), ruleset_of(key));
            assert_eq!(
                (&a.id, &a.name, a.approximate, &a.judge, &a.combo, &a.fail),
                (&b.id, &b.name, b.approximate, &b.judge, &b.combo, &b.fail),
                "{key:?}"
            );
            assert_eq!(
                (&a.grades, &a.names, &a.danoni, &a.stepmania, &a.ddi),
                (&b.grades, &b.names, &b.danoni, &b.stepmania, &b.ddi),
                "{key:?}"
            );
            assert_eq!(a.key(), b.key(), "{key:?}");
        }
    }

    /// Round DW: what a summary's results show is what the play's own
    /// results showed of the same numbers (its grade, score, EX, lamp,
    /// every judgment's count and every stat), under DDI (its early and
    /// late counts a tier not kept: left out), ITG, ITG FA+ and DDR A;
    /// with no graphs, no replay, no offset, nothing revealed, and the
    /// why and the when as its notes.
    #[test]
    fn a_summary_shows_what_the_plays_results_showed_of_its_numbers() {
        let song = song();
        let layout = Layout::builtin("dance-single").unwrap();
        let mut rules: Vec<RulesetKey> = vec![ddi_key()];
        for id in ["itg", "itg-fa+", "ddr-a"] {
            rules.push(presets::by_id(id).unwrap().key());
        }
        for key in rules {
            for bias in [Some(0.0), Some(0.03), None] {
                let (_, results) = play(&song, 0, &key, bias);
                let ruleset = key.build(&song.charts[0]);
                let full = results_data(&PlayInfo {
                    results: &results,
                    ruleset: &ruleset,
                    layout: &layout,
                    song: SongEntry::default(),
                    chart: "Single · HARD 9".into(),
                    mods: Vec::new(),
                    device_changed: false,
                    video_notes: Vec::new(),
                    offset: None,
                    autoplay: false,
                });
                let s = shown(&key, Worked::from_results(&results));
                let d = summary_data(&s, "Butterfly Wings", "Somebody", "Single · HARD 9");
                let what = format!("{} {bias:?}", key.id);
                assert_eq!(d.kind, ResultsKind::Summary);
                assert_eq!((&d.grade, &d.score, &d.ex), (&full.grade, &full.score, &full.ex), "{what}");
                assert_eq!((d.failed, d.quit), (full.failed, full.quit), "{what}");
                if !results.failed {
                    assert_eq!(d.lamp, full.lamp, "{what}");
                }
                assert_eq!(d.line, full.line, "{what}");
                assert_eq!(d.mods, ruleset_summary(&key).join(" · "), "{what}");
                let unsided = |j: &super::super::data::JudgementCount| (j.name.clone(), j.color.clone(), j.count);
                assert_eq!(
                    d.judgements.iter().map(unsided).collect::<Vec<_>>(),
                    full.judgements.iter().map(unsided).collect::<Vec<_>>(),
                    "{what}"
                );
                assert!(d.judgements.iter().all(|j| j.sides.is_none()));
                // DDR A's flare skill is not kept by a summary: left out.
                let flare = String::from(rm::flare_skill());
                let kept: Vec<_> = full.stats.iter().filter(|(k, _)| *k != flare).cloned().collect();
                assert_eq!(d.stats, kept, "{what}");
                assert_eq!((d.song.title.as_str(), d.song.artist.as_str()), ("Butterfly Wings", "Somebody"));
                assert!(d.panel_sets.is_empty() && d.hits.is_empty() && d.life.is_empty());
                assert_eq!((d.offset, d.reveal.clone(), d.next_grade.clone()), (None, None, None));
                assert_eq!(
                    d.notes,
                    [
                        String::from(hm::summary_gone()),
                        String::from(rm::played_at("2026-12-09 14:50")),
                    ]
                );
            }
        }
    }

    /// The why: the song gone, or its chart changed since; an autoplayed
    /// play marked as its results mark it.
    #[test]
    fn a_summary_says_why_and_marks_autoplay() {
        let song = song();
        let key = ddi_key();
        let (_, results) = play(&song, 0, &key, Some(0.0));
        let mut s = shown(&key, Worked::from_results(&results));
        s.why = SummaryWhy::ChartChanged;
        s.autoplay = true;
        let d = summary_data(&s, "T", "", "");
        assert_eq!(d.notes[0], String::from(hm::summary_chart_changed()));
        assert_eq!(d.notes[2], String::from(rm::note_autoplay()));
        assert_eq!(d.line, format!("DDI · {AUTOPLAY_MARK}"));
        assert_eq!(d.lamp.as_deref(), Some(AUTOPLAY_MARK));
    }
}
