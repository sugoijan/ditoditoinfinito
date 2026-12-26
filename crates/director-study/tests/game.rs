//! The game runs the director core as the study does (round S2a, plan
//! `announcer-revamp`): a few of the study's scenarios, their moments
//! raised on the game's announcer (`ddi_session::announcer::Announcer`)
//! over a voice of the same pack, give the trace the study's run gives:
//! for each moment the same line, the same fate, said at the same time,
//! cut where it was cut.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use ddi_director_study::study::{self, Scenario};
use ddi_library::announcer::{BattleMark, Line};
use ddi_platform::{AudioBackend, ClockSample, DeviceFingerprint, SoundId};
use ddi_session::announcer::trace::Step;
use ddi_session::announcer::{Announcer, Timing, Voice, rules};
use ddi_voice_director::{Pack, Rules};

/// Scenarios of a play, a stage and the results, under the defaults,
/// whose lines are the game's.
const SCENARIOS: &[&str] = &[
    "show-play-full-combo",
    "show-play-life",
    "show-play-lives",
    "draft-combo-end",
    "draft-results",
    "draft-stage-queue",
    "show-final-stage",
    "stress-ten-in-a-second",
    "stress-urgent-on-urgent",
    // Step 2's (round S2b): the lamp at the play's end, DDI's grade and
    // what follows it, a battle stage's end.
    "lamp-full-combo-a",
    "lamp-glorious-flag-ss",
    "lamp-clear-c",
    "lamp-failed",
    "lamp-absolute",
    "lamp-skip",
    "record-near-next",
    "stage-middle-up",
    "stage-final",
    "stage-shared-first",
    "stage-skip",
    "stage-reduced",
    "stage-confirmed-late",
    "stage-no-lines",
    "stage-last-one-standing",
    // A stage's marks (round MK2): each in cleared's place, the higher of
    // two, cleared where the pack lacks the highest's line, none under a
    // lamp above Clear.
    "stage-mark",
    "stage-mark-knockout",
    "stage-mark-climbed-back",
    "stage-mark-never-in-trouble",
    "stage-mark-two",
    "stage-mark-under-lamp",
    "stage-mark-no-line",
    // Dropped where cleared would be (review 8): after the last one
    // standing settled the stage.
    "stage-mark-after-last-standing",
    // A lamp above Clear is told there; not where the pack lacks its line
    // and it would come down to cleared.
    "stage-lamp-after-last-standing",
    "stage-lamp-after-last-standing-no-line",
    // A stage of two won by a knockout (review 8's follow-up): the
    // knockout's line in place of last one standing, and the pack without
    // it saying last one standing.
    "stage-knockout-of-two",
    "stage-knockout-of-two-no-line",
    // Step 3's retort (round S3b): it cuts the milestone and tells the
    // break.
    "draft-retort",
];

/// Plays nothing: a buffer is its length in seconds.
#[derive(Default)]
struct Fake {
    voiced: SoundId,
}

impl AudioBackend for Fake {
    type Buffer = f64;
    type Error = String;
    fn sample_rate(&self) -> f64 {
        48_000.0
    }
    fn master_ramp(&mut self, _: Option<f32>, _: f32, _: Option<f64>, _: f64) {}
    fn set_volume(&mut self, _: SoundId, _: f32, _: f64) {}
    fn stop_all(&mut self) {}
    fn stop_music(&mut self) {}
    fn running(&self) -> bool {
        true
    }
    fn buffer_from_pcm(&self, _: Vec<Vec<f32>>, _: f64) -> Result<f64, String> {
        Ok(0.0)
    }
    fn fingerprint(&self) -> Option<DeviceFingerprint> {
        None
    }
    fn now(&self) -> ClockSample {
        ClockSample::default()
    }
    fn play(&mut self, _: &f64, _: f64, _: f64, _: f32) -> Result<SoundId, String> {
        Ok(1)
    }
    fn duration(&self, b: &f64) -> f64 {
        *b
    }
    fn play_voice(&mut self, _: &f64, _: f64, _: f32) -> Result<SoundId, String> {
        self.voiced += 1;
        Ok(self.voiced)
    }
}

fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The game's voice of `pack`: each line's takes in order, each a sound
/// of its length with its tail (its length less its voice).
fn voice(pack: &Pack) -> Voice<f64> {
    let mut v = Voice::default();
    for l in &pack.lines {
        let line = Line::parse(&l.id).unwrap_or_else(|| panic!("{}: not the game's", l.id));
        assert!(l.class.is_none() && l.sense.is_none(), "{}", l.id);
        v.expect([line]);
        for t in &l.takes {
            v.add_sound(line, None, None, None, t.length, t.length - t.voiced);
        }
    }
    v
}

/// What a trace says of each entry: its line, its fate, when it was said
/// and cut.
type Told = (usize, Option<String>, String, Vec<(&'static str, f64)>);

#[test]
fn the_game_s_announcer_decides_as_the_study_s_run() {
    let pack: Pack = serde_json::from_str(&read(&dir().join("golden/pack.json"))).unwrap();
    for id in SCENARIOS {
        let s: Scenario =
            serde_json::from_str(&read(&dir().join(format!("scenarios/{id}.json")))).unwrap();
        let r = study::with_sets(&s, &Rules::default()).unwrap();
        assert_eq!(
            serde_json::to_value(&r).unwrap(),
            serde_json::to_value(rules()).unwrap(),
            "{id}: the game's rules are the defaults"
        );
        let moments = study::moments(&s, rules());
        let (pack, _) = study::with_assumed(&s, &pack);
        let run = ddi_voice_director::run(rules(), &pack, s.place, &moments);
        // The game: its moments raised instant by instant, as the study's
        // run raises them, then run on to their end.
        let mut audio = Fake::default();
        let mut a = Announcer::new(
            true,
            1.0,
            None,
            Timing {
                start: 0.0,
                offset: 0.0,
                rate: 1.0,
            },
            None,
        )
        .director_in(s.place);
        a.set_voice(Rc::new(RefCell::new(voice(&pack))));
        let mut order: Vec<usize> = (0..moments.len()).collect();
        order.sort_by(|&x, &y| moments[x].at.total_cmp(&moments[y].at).then(x.cmp(&y)));
        let mut i = 0;
        while i < order.len() {
            let t = moments[order[i]].at;
            let j = (i..order.len())
                .find(|&j| moments[order[j]].at != t)
                .unwrap_or(order.len());
            let group: Vec<_> = order[i..j].iter().map(|&k| moments[k].clone()).collect();
            a.raise(&mut audio, t, &group);
            i = j;
        }
        a.flush(&mut audio);
        let fate = |f: &dyn std::fmt::Debug| format!("{f:?}");
        let study: Vec<Told> = run
            .trace
            .iter()
            .map(|e| {
                let steps = e
                    .steps
                    .iter()
                    .filter_map(|s| match s {
                        ddi_voice_director::Step::Said { at, .. } => Some(("said", *at)),
                        ddi_voice_director::Step::Cut { at, .. } => Some(("cut", *at)),
                        _ => None,
                    })
                    .collect();
                (e.id, e.line.clone(), fate(&e.fate), steps)
            })
            .collect();
        let game: Vec<Told> = a
            .trace
            .entries()
            .map(|e| {
                let steps = e
                    .steps
                    .iter()
                    .filter_map(|s| match s {
                        Step::Said { at, .. } => Some(("said", *at)),
                        Step::Cut { at, .. } => Some(("cut", *at)),
                        _ => None,
                    })
                    .collect();
                (e.id, e.line.clone(), fate(&e.fate), steps)
            })
            .collect();
        assert!(!study.is_empty(), "{id}");
        assert_eq!(game.len(), study.len(), "{id}: {game:#?}\n{study:#?}");
        for (g, s) in game.iter().zip(&study) {
            assert_eq!((g.0, &g.1, &g.2), (s.0, &s.1, &s.2), "{id}");
            assert_eq!(g.3.len(), s.3.len(), "{id} #{}", g.0);
            for (x, y) in g.3.iter().zip(&s.3) {
                assert!(
                    x.0 == y.0 && (x.1 - y.1).abs() < 1e-9,
                    "{id} #{}: {x:?} {y:?}",
                    g.0
                );
            }
        }
    }
}

/// The game raises what the study's model of step 2 raises (round S2b):
/// the play's end under DDI from its lamp ([`study::end_of`]), the
/// results' lines from the grade and what the history said
/// ([`study::says_of`]), a battle stage's place and the change in its
/// standings or the match's place ([`study::stage_place_kind`],
/// [`study::standings_kind`], [`study::match_place_kind`]), each the line
/// of the kind the study names.
#[test]
fn the_game_raises_the_lines_the_study_s_model_raises() {
    use ddi_engine::rules::FullCombo;
    use ddi_engine::rules::ddi::{self, Lamp};
    use ddi_session::announcer::{Ending, Prior, ddi_results_lines, moments};
    let kind_line = |kind: &str, line: Option<String>, game: Line| match line {
        Some(l) => assert_eq!(game.folder(), l, "{kind}"),
        None => assert_eq!(moments::kind(game), kind, "{}", game.folder()),
    };
    let lamps = [
        (Lamp::Failed, "failed"),
        (Lamp::Clear, "clear"),
        (Lamp::BreakFlag, "break_flag"),
        (Lamp::FullCombo, "full_combo"),
        (Lamp::GreatFlag, "great_flag"),
        (Lamp::GloriousFullCombo, "glorious_full_combo"),
        (Lamp::GloriousFlag, "glorious_flag"),
        (Lamp::AmazingFullCombo, "amazing_full_combo"),
        (Lamp::AbsoluteDito, "absolute_dito"),
    ];
    for (lamp, name) in lamps {
        let facts = study::Facts {
            lamp: name.into(),
            ..study::Facts::default()
        };
        let want = study::end_of(&facts, false);
        let failed = lamp == Lamp::Failed;
        let full = if lamp >= Lamp::FullCombo {
            FullCombo::FC
        } else {
            FullCombo::None
        };
        let game = moments::end_lines_of(failed, full, Some(lamp));
        assert_eq!(game.len(), want.len(), "{name}");
        for ((kind, line), g) in want.into_iter().zip(game) {
            kind_line(kind, line, g);
        }
    }
    // A battle stage's end (review 8, M3): the session's own choice of
    // its marks (`moments::stage_end_lines`, what
    // `Announcer::stage_play_end_marked` says), for every lamp and every
    // set of marks earned (two and more among them), against the study's
    // model with the same facts: the lamp's gate, the highest mark, the
    // marks handed back only where cleared would be said. The study lists a
    // play's marks in any order (here lowest first); the session has them
    // highest first, as `ddi_session::battle::marks::earned` gives them.
    for (lamp, name) in lamps {
        for set in 0..16u8 {
            let earned: Vec<BattleMark> = BattleMark::ALL
                .into_iter()
                .enumerate()
                .filter(|(k, _)| set & (1 << k) != 0)
                .map(|(_, m)| m)
                .collect();
            let facts = study::Facts {
                lamp: name.into(),
                marks: earned
                    .iter()
                    .rev()
                    .map(|m| m.name().replace(' ', "_"))
                    .collect(),
                ..study::Facts::default()
            };
            let want = study::end_of(&facts, true);
            let failed = lamp == Lamp::Failed;
            let full = if lamp >= Lamp::FullCombo {
                FullCombo::FC
            } else {
                FullCombo::None
            };
            let (game, read) = moments::stage_end_lines(failed, full, Some(lamp), &earned);
            let what = format!("{name} {earned:?}");
            assert_eq!(game.len(), want.len(), "{what}: {game:?} {want:?}");
            for ((kind, line), g) in want.iter().cloned().zip(game) {
                kind_line(kind, line, g);
            }
            let cleared_place = matches!(want[..], [("cleared" | "end_mark", _)]);
            assert_eq!(read.is_some(), cleared_place, "{what}");
        }
    }
    // The same for the facts each of the study's mark scenarios gives,
    // and those of a stage of two won by a knockout (its mark the
    // knockout's).
    let marked =
        |id: &&&str| id.starts_with("stage-mark") || id.starts_with("stage-knockout-of-two");
    for id in SCENARIOS.iter().filter(marked) {
        let s: Scenario =
            serde_json::from_str(&read(&dir().join(format!("scenarios/{id}.json")))).unwrap();
        let facts = s
            .happenings
            .iter()
            .find_map(|h| match h {
                study::Happening::ResultsOpen { facts, .. } => facts.clone(),
                _ => None,
            })
            .unwrap_or_else(|| panic!("{id}: its facts"));
        let lamp = lamps.iter().find(|l| l.1 == facts.lamp).unwrap().0;
        let mut earned: Vec<BattleMark> = facts
            .marks
            .iter()
            .map(|w| BattleMark::of_word(w).unwrap_or_else(|| panic!("{id}: {w}")))
            .collect();
        earned.sort();
        let full = if lamp >= Lamp::FullCombo {
            FullCombo::FC
        } else {
            FullCombo::None
        };
        let (game, _) = moments::stage_end_lines(lamp == Lamp::Failed, full, Some(lamp), &earned);
        let want = study::end_of(&facts, true);
        assert_eq!(game.len(), want.len(), "{id}");
        for ((kind, line), g) in want.into_iter().zip(game) {
            kind_line(kind, line, g);
        }
    }
    let grades = ddi_engine::rules::presets::ddi().grades;
    let names: Vec<&str> = std::iter::once(ddi::ABSOLUTE_DITO)
        .chain(ddi::GRADES.iter().map(|g| g.0))
        .collect();
    for grade in names {
        for failed in [false, true] {
            for (first_clear, new_record) in [(false, false), (true, false), (false, true)] {
                for near_next in [false, true] {
                    let facts = study::Facts {
                        lamp: if failed { "failed" } else { "clear" }.into(),
                        first_clear,
                        new_record,
                        near_next,
                        ..study::Facts::default()
                    };
                    let want = study::says_of(&facts, Some(grade));
                    let ending = Ending {
                        quit: false,
                        failed,
                        grade: grade.to_string(),
                        full_combo: FullCombo::None,
                        score: if new_record { 0.9 } else { 0.5 },
                        near_next: near_next && !failed,
                        combo_w4: false,
                    };
                    let prior = Prior {
                        played: !first_clear,
                        cleared: !first_clear,
                        best: 0.7,
                    };
                    let game = ddi_results_lines(Some(prior), &ending, &grades);
                    let what = format!("{grade} {failed} {first_clear} {new_record} {near_next}");
                    assert_eq!(game.len(), want.len(), "{what}: {game:?} {want:?}");
                    for (say, g) in want.into_iter().zip(game) {
                        kind_line(&say.kind, say.line, g);
                    }
                }
            }
        }
    }
    use ddi_ui::screens::results::Standing;
    for place in 1..=5u16 {
        for shared in [false, true] {
            for before in [None, Some(1), Some(2), Some(4)] {
                for after in 1..=4u16 {
                    for final_stage in [false, true] {
                        let st = Standing {
                            place,
                            shared,
                            before,
                            after,
                            after_shared: shared,
                            final_stage,
                        };
                        let placed = Line::Battle(ddi_session::announcer::stage_place(&st));
                        assert_eq!(
                            moments::kind(placed),
                            study::stage_place_kind(place, shared)
                        );
                        let change = ddi_session::announcer::standing_change(&st)
                            .map(|e| moments::kind(Line::Battle(e)));
                        let want = if final_stage {
                            Some(study::match_place_kind(after, shared))
                        } else {
                            study::standings_kind(before, after)
                        };
                        assert_eq!(change, want, "{st:?}");
                    }
                }
            }
        }
    }
}
