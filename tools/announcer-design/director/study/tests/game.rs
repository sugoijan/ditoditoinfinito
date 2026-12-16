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
use ddi_library::announcer::Line;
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
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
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
            v.add_tailed(line, t.length, t.length - t.voiced);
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
