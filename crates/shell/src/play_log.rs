//! A play's story in the log (round LP, `docs/plans/logging.md`, "A
//! play's records"): its load part by part, the parts it gave up, and
//! what the shell saw of it once it was over, the same records from both
//! shells through the same calls. A handful of records a play, never one
//! a frame; a song by its library id and a chart by its index, never a
//! file's path or a title. The session says the play's start and its end
//! itself (`ddi_session::play::records`).
//!
//! Times are host milliseconds the shell hands in (desktop's host clock,
//! the web's `performance.now()`), so the records are the same on a fake
//! clock in the tests.

use ddi_session::hand_load::HandStep;
use ddi_ui::state::history::ReplayCheck;

/// The parts of a play's load, each said once as it is ready.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Chart,
    Music,
    Skin,
    Scripts,
    Pictures,
    Announcer,
}

impl Part {
    pub const ALL: [Part; 6] = [
        Part::Chart,
        Part::Music,
        Part::Skin,
        Part::Scripts,
        Part::Pictures,
        Part::Announcer,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Part::Chart => "chart",
            Part::Music => "music",
            Part::Skin => "skin",
            Part::Scripts => "scripts",
            Part::Pictures => "pictures",
            Part::Announcer => "announcer",
        }
    }
}

/// Where a play's skin came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkinFrom {
    /// Read and built for this play.
    Load,
    /// The one an earlier load of the same skin left (the web's
    /// `noteskin_cache`).
    Kept,
    /// Nothing to read: the built-in arrows.
    BuiltIn,
    /// Built without its Lua, its load given up (the clock's backstop,
    /// `NoteskinPlay::stand_in`): tried again at the next play.
    StandIn,
}

impl SkinFrom {
    pub fn name(self) -> &'static str {
        match self {
            SkinFrom::Load => "load",
            SkinFrom::Kept => "kept",
            SkinFrom::BuiltIn => "built-in",
            SkinFrom::StandIn => "stand-in",
        }
    }
}

/// Milliseconds to a tenth (`ddi_session::play::rounded`).
fn tenth(ms: f64) -> f64 {
    ddi_session::play::rounded(ms, 10.0)
}

/// A play's load watched from when it was asked for: which parts were
/// said, so each is said once and the load's end says what it kept from
/// before (a retry's prompt reads only what changed).
#[derive(Clone, Debug)]
pub struct Load {
    song: String,
    chart: usize,
    asked_ms: f64,
    told: Vec<Part>,
    loaded: bool,
}

impl Load {
    /// Song `song` (its library id, as a record says it), chart `chart`,
    /// asked for at `now_ms`.
    pub fn new(song: ddi_ui::said::Song<'_>, chart: usize, now_ms: f64) -> Load {
        Load {
            song: song.id().to_string(),
            chart,
            asked_ms: now_ms,
            told: Vec::new(),
            loaded: false,
        }
    }

    /// The same play asked for again at `now_ms` (a retry, a prompt
    /// after an interruption): what it keeps is not read again.
    pub fn again(&mut self, now_ms: f64) {
        self.asked_ms = now_ms;
        self.told.clear();
        self.loaded = false;
    }

    /// The song's library id, as a record says it.
    pub fn song(&self) -> ddi_ui::said::Song<'_> {
        ddi_ui::said::song(&self.song)
    }

    /// Since the play was asked for, milliseconds.
    fn at(&self, now_ms: f64) -> f64 {
        tenth((now_ms - self.asked_ms).max(0.0))
    }

    /// `part` said now, the first time only.
    fn first(&mut self, part: Part) -> bool {
        if self.told.contains(&part) {
            return false;
        }
        self.told.push(part);
        true
    }

    /// The chart read (its layout's id), `took_ms` its own time where the
    /// shell measured it.
    pub fn chart_read(&mut self, now_ms: f64, layout: &str, took_ms: Option<f64>) {
        if self.first(Part::Chart) {
            ddi_log::info!(
                target: "ddi::play",
                song = %ddi_ui::said::song(&self.song),
                chart = self.chart,
                layout,
                at_ms = self.at(now_ms),
                took_ms = took_ms.map(tenth),
                "chart read"
            );
        }
    }

    /// The music decoded: `length_s` long at `rate_hz`.
    pub fn music_decoded(
        &mut self,
        now_ms: f64,
        length_s: f64,
        rate_hz: f64,
        took_ms: Option<f64>,
    ) {
        if self.first(Part::Music) {
            ddi_log::info!(
                target: "ddi::play",
                length_s = tenth(length_s * 1000.0) / 1000.0,
                rate_hz,
                at_ms = self.at(now_ms),
                took_ms = took_ms.map(tenth),
                "music decoded"
            );
        }
    }

    /// The skin `skin` (its key) ready, from `from`. A stand-in is a part
    /// given up ([`given_up`]). An imported skin is said `imported`, never
    /// by its key, its folder's name (`ddi_noteskin::said`, round LG2);
    /// the built-in arrows `built-in`.
    pub fn skin_ready(&mut self, now_ms: f64, skin: &str, from: SkinFrom) {
        if self.first(Part::Skin) {
            let skin = match from {
                SkinFrom::BuiltIn => ddi_noteskin::said::Said::ours("built-in"),
                _ => ddi_noteskin::said::skin(skin),
            };
            ddi_log::info!(
                target: "ddi::play",
                skin = %skin,
                from = from.name(),
                at_ms = self.at(now_ms),
                "skin ready"
            );
            if from == SkinFrom::StandIn {
                given_up(Part::Skin, "stand-in");
            }
        }
    }

    /// The song's scripted backgrounds ready (`scripts`: it has some that
    /// load; `failed`: they did not load, the song's pictures show).
    pub fn scripts_ready(&mut self, now_ms: f64, scripts: bool, failed: bool) {
        if self.first(Part::Scripts) {
            ddi_log::info!(
                target: "ddi::play",
                scripts,
                at_ms = self.at(now_ms),
                "scripts ready"
            );
            if failed {
                given_up(Part::Scripts, "not loaded");
            }
        }
    }

    /// The song's pictures read: `shown` of them, `missing` not (no such
    /// file, or one that did not decode; given up).
    pub fn pictures_ready(&mut self, now_ms: f64, shown: usize, missing: usize) {
        if self.first(Part::Pictures) {
            ddi_log::info!(
                target: "ddi::play",
                shown,
                missing,
                at_ms = self.at(now_ms),
                "pictures ready"
            );
            if missing > 0 {
                given_up(Part::Pictures, "not read");
            }
        }
    }

    /// The announcer's sounds decoded: `sounds` of them (the web's, those
    /// decoded by the play's start: nothing waits for the rest).
    pub fn announcer_ready(&mut self, now_ms: f64, sounds: usize) {
        if self.first(Part::Announcer) {
            ddi_log::info!(
                target: "ddi::play",
                sounds,
                at_ms = self.at(now_ms),
                "announcer ready"
            );
        }
    }

    /// Everything the play waits for is in, at its start: how long the
    /// load took, and the parts it did not read again (kept from the
    /// play before, or none to read; left out where every part was).
    /// Once a load.
    pub fn loaded(&mut self, now_ms: f64) {
        if std::mem::replace(&mut self.loaded, true) {
            return;
        }
        let kept: Vec<&str> = Part::ALL
            .iter()
            .filter(|p| !self.told.contains(p))
            .map(|p| p.name())
            .collect();
        ddi_log::info!(
            target: "ddi::play",
            song = %ddi_ui::said::song(&self.song),
            chart = self.chart,
            took_ms = self.at(now_ms),
            not_read = (!kept.is_empty()).then(|| kept.join(",")),
            "play loaded"
        );
    }
}

/// A part of a play given up (`kind`: what became of it, in a word or
/// two): the play goes on without it.
pub fn given_up(part: Part, kind: &str) {
    ddi_log::warn!(target: "ddi::play", part = part.name(), kind, "a part of the play was given up");
}

/// The frames a play drew, and of them those that missed their refresh
/// (an interval over [`ddi_session::stutter::LATE`] periods: what the
/// frame recorder calls late), with the longest interval. Counted by the
/// play's view a frame; said once, as the play is over.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Frames {
    pub frames: u32,
    pub late: u32,
    pub worst_ms: f64,
    last_ms: Option<f64>,
}

impl Frames {
    /// A frame at `now_ms` on a display refreshing at `refresh_hz`.
    pub fn frame(&mut self, now_ms: f64, refresh_hz: f64) {
        if let Some(last) = self.last_ms {
            let interval = now_ms - last;
            if interval > 0.0 {
                self.frames += 1;
                self.worst_ms = self.worst_ms.max(interval);
                if refresh_hz > 0.0 && interval > ddi_session::stutter::LATE * 1000.0 / refresh_hz {
                    self.late += 1;
                }
            }
        }
        self.last_ms = Some(now_ms);
    }
}

/// What the shell saw of a play once it was over.
pub struct Over<'a> {
    pub song: ddi_ui::said::Song<'a>,
    pub chart: usize,
    pub frames: Frames,
    /// The dancing hand's state at the end (`dance::Preview::status`;
    /// `None`: no hand for the play), and the load steps it took
    /// (`ddi_session::hand_load`).
    pub hand: Option<&'static str>,
    pub hand_steps: &'a [(HandStep, f64)],
    /// The sound's dropouts during the play, where the shell counts them
    /// (desktop's).
    pub xruns: Option<u64>,
}

/// The play over, as its shell saw it: one record; a hand that gave up
/// (stopped, or a chart it could not play) one warning more.
pub fn over(o: &Over<'_>) {
    let steps: Vec<&str> = o.hand_steps.iter().map(|(s, _)| s.name()).collect();
    ddi_log::info!(
        target: "ddi::play",
        song = %o.song,
        chart = o.chart,
        frames = o.frames.frames,
        late_frames = o.frames.late,
        worst_frame_ms = tenth(o.frames.worst_ms),
        hand = o.hand,
        hand_steps = (!steps.is_empty()).then(|| steps.join(",")),
        xruns = o.xruns,
        "play over"
    );
    if let Some(kind @ ("stopped" | "unsupported")) = o.hand {
        ddi_log::warn!(target: "ddi::play", kind, "the dancing hand gave up");
    }
}

/// The play history kept play `play`.
pub fn kept(play: &str) {
    ddi_log::info!(target: "ddi::history", play, "play kept");
}

/// The play history did not keep a play: data lost, an `error` (round
/// S6C: the web's was a warning, desktop's an error).
pub fn not_kept(error: &ddi_noteskin::said::Said) {
    ddi_log::error!(target: "ddi::history", error = %error, "the play was not kept");
}

/// The play history did not remove a play.
pub fn not_removed(error: &ddi_noteskin::said::Said) {
    ddi_log::warn!(target: "ddi::history", error = %error, "a play was not removed");
}

/// The play history was not read: the player sees none, an `error`
/// (round S6C: the web's was a warning, desktop's an error).
pub fn history_unread(error: &ddi_noteskin::said::Said) {
    ddi_log::error!(target: "ddi::history", error = %error, "the play history was not read");
}

/// Kept play `play`'s replay judged against its record: a warning where
/// they differ, with what differed, a word a way (`inputs`, `timing`,
/// `score`, `not compared`).
pub fn replay_checked(play: &str, check: &ReplayCheck) {
    use ddi_ui::state::history::ReplayProblem;
    if check.matches {
        // As it was compared (round QL: desktop's report said it).
        ddi_log::debug!(
            target: "ddi::replay",
            play,
            with_record = check.with_record,
            "the replay matches its play"
        );
        return;
    }
    let problems: Vec<&str> = check
        .problems
        .iter()
        .map(|p| match p {
            ReplayProblem::Inputs => "inputs",
            ReplayProblem::Timing => "timing",
            ReplayProblem::Score => "score",
            ReplayProblem::Refused(_) => "not compared",
        })
        .collect();
    ddi_log::warn!(
        target: "ddi::replay",
        play,
        with_record = check.with_record,
        problems = %problems.join(","),
        "the replay differs"
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use ddi_log::{Level, Record};
    use ddi_ui::state::history::ReplayProblem;

    use ddi_log::testing::text;

    fn messages(records: &[Record]) -> Vec<(Level, &str)> {
        records
            .iter()
            .map(|r| (r.level, r.message.as_str()))
            .collect()
    }

    #[test]
    fn a_skin_ready_names_an_imported_skin_by_no_name() {
        let cap = ddi_log::testing::capture("info");
        let mut load = Load::new(ddi_ui::said::song("u-0123456789abcdef"), 2, 1000.0);
        load.skin_ready(1300.0, "dance/someone's skin", SkinFrom::Load);
        let mut load = Load::new(ddi_ui::said::song("u-0123456789abcdef"), 2, 1000.0);
        load.skin_ready(1300.0, "bundled:dance/infinito", SkinFrom::Kept);
        let records = cap.take();
        assert_eq!(records.len(), 2);
        assert!(
            records.iter().all(|r| !format!("{r:?}").to_lowercase().contains("someone")),
            "{records:?}"
        );
        assert_eq!(text(&records[0], "skin").as_deref(), Some("imported"));
        assert_eq!(
            text(&records[1], "skin").as_deref(),
            Some("bundled:dance/infinito")
        );
    }

    #[test]
    fn a_load_says_each_part_once_and_what_it_did_not_read() {
        let cap = ddi_log::testing::capture("info");
        let mut load = Load::new(ddi_ui::said::song("u-0123456789abcdef"), 2, 1000.0);
        load.chart_read(1012.34, "dance-single", Some(8.0));
        load.chart_read(1013.0, "dance-single", None);
        load.music_decoded(1250.0, 95.5, 48_000.0, Some(230.0));
        load.skin_ready(1300.0, "dance/Infinito", SkinFrom::Load);
        load.scripts_ready(1310.0, false, false);
        load.pictures_ready(1320.0, 1, 1);
        load.loaded(1400.0);
        load.loaded(1500.0);
        let records = cap.take();
        assert_eq!(
            messages(&records),
            [
                (Level::Info, "chart read"),
                (Level::Info, "music decoded"),
                (Level::Info, "skin ready"),
                (Level::Info, "scripts ready"),
                (Level::Info, "pictures ready"),
                (Level::Warn, "a part of the play was given up"),
                (Level::Info, "play loaded"),
            ]
        );
        assert_eq!(
            text(&records[0], "song").as_deref(),
            Some("u-0123456789abcdef")
        );
        assert_eq!(text(&records[0], "at_ms").as_deref(), Some("12.3"));
        assert_eq!(text(&records[0], "took_ms").as_deref(), Some("8"));
        assert_eq!(text(&records[5], "part").as_deref(), Some("pictures"));
        assert_eq!(text(&records[5], "kind").as_deref(), Some("not read"));
        assert_eq!(text(&records[6], "took_ms").as_deref(), Some("400"));
        assert_eq!(text(&records[6], "not_read").as_deref(), Some("announcer"));
        // Again: only what is read again is said.
        load.again(2000.0);
        load.skin_ready(2100.0, "dance/Infinito", SkinFrom::StandIn);
        load.loaded(2200.0);
        let records = cap.take();
        assert_eq!(
            messages(&records),
            [
                (Level::Info, "skin ready"),
                (Level::Warn, "a part of the play was given up"),
                (Level::Info, "play loaded"),
            ]
        );
        assert_eq!(text(&records[1], "kind").as_deref(), Some("stand-in"));
        assert_eq!(
            text(&records[2], "not_read").as_deref(),
            Some("chart,music,scripts,pictures,announcer")
        );
        // Every part told: nothing said of what was not read.
        let mut load = Load::new(ddi_ui::said::song("u-0123456789abcdef"), 2, 3000.0);
        load.chart_read(3010.0, "dance-single", None);
        load.music_decoded(3020.0, 95.5, 48_000.0, None);
        load.skin_ready(3030.0, "dance/Infinito", SkinFrom::Load);
        load.scripts_ready(3040.0, false, false);
        load.pictures_ready(3050.0, 1, 0);
        load.announcer_ready(3060.0, 47);
        load.loaded(3070.0);
        let records = cap.take();
        let loaded = records.last().unwrap();
        assert_eq!(loaded.message, "play loaded");
        assert_eq!(loaded.field("not_read"), None);
    }

    #[test]
    fn frames_count_the_late_ones() {
        let mut f = Frames::default();
        // 60 Hz: 16.7 ms on time, 24.9 ms within the bound (1.5 periods), 40 ms late.
        for at in [0.0, 16.7, 33.4, 50.1, 90.1, 106.8, 131.7] {
            f.frame(at, 60.0);
        }
        assert_eq!((f.frames, f.late), (6, 1));
        assert!((f.worst_ms - 40.0).abs() < 1e-6);
    }

    /// Round LG3 (code review 4): a song played from a share (a link's,
    /// a room's) is `shared:<n>` in its records, never its share's id,
    /// which reads it.
    #[test]
    fn a_shared_songs_play_names_no_share() {
        let cap = ddi_log::testing::capture("info");
        let mut load = Load::new(ddi_ui::said::song("shared:AbCdEf123456:0"), 2, 0.0);
        load.chart_read(10.0, "dance-single", Some(5.0));
        load.loaded(20.0);
        over(&Over {
            song: ddi_ui::said::song("shared:AbCdEf123456:0"),
            chart: 2,
            frames: Frames::default(),
            hand: None,
            hand_steps: &[],
            xruns: None,
        });
        let records = cap.take();
        assert_eq!(records.len(), 3);
        for r in &records {
            assert!(!r.line().contains("AbCdEf"), "{}", r.line());
            assert_eq!(text(r, "song").as_deref(), Some("shared:0"));
        }
    }

    #[test]
    fn a_play_over_says_its_frames_and_a_hand_that_gave_up() {
        let cap = ddi_log::testing::capture("info");
        let frames = Frames {
            frames: 600,
            late: 3,
            worst_ms: 51.04,
            ..Default::default()
        };
        over(&Over {
            song: ddi_ui::said::song("beatucada"),
            chart: 1,
            frames,
            hand: Some("stopped"),
            hand_steps: &[(HandStep::Lighter, 12.0)],
            xruns: Some(0),
        });
        over(&Over {
            song: ddi_ui::said::song("beatucada"),
            chart: 1,
            frames,
            hand: None,
            hand_steps: &[],
            xruns: None,
        });
        let records = cap.take();
        assert_eq!(
            messages(&records),
            [
                (Level::Info, "play over"),
                (Level::Warn, "the dancing hand gave up"),
                (Level::Info, "play over"),
            ]
        );
        assert_eq!(text(&records[0], "late_frames").as_deref(), Some("3"));
        assert_eq!(text(&records[0], "worst_frame_ms").as_deref(), Some("51"));
        assert_eq!(text(&records[0], "hand_steps").as_deref(), Some("lighter"));
        assert_eq!(text(&records[1], "kind").as_deref(), Some("stopped"));
        // Nothing where there is nothing: no hand, no dropouts counted.
        assert!(records[2].field("hand").is_none() && records[2].field("xruns").is_none());
    }

    #[test]
    fn a_replay_that_differs_is_a_warning_and_one_that_matches_is_quiet() {
        let cap = ddi_log::testing::capture("info");
        replay_checked(
            "1700000000000-1",
            &ReplayCheck {
                matches: true,
                with_record: true,
                problems: Vec::new(),
            },
        );
        replay_checked(
            "1700000000000-1",
            &ReplayCheck {
                matches: false,
                with_record: true,
                problems: vec![ReplayProblem::Timing, ReplayProblem::Score],
            },
        );
        kept("1700000000000-1");
        let records = cap.take();
        assert_eq!(
            messages(&records),
            [
                (Level::Warn, "the replay differs"),
                (Level::Info, "play kept")
            ]
        );
        assert_eq!(records[0].target, "ddi::replay");
        assert_eq!(
            text(&records[0], "problems").as_deref(),
            Some("timing,score")
        );
        assert_eq!(records[1].target, "ddi::history");
        // Round QL: the match said at debug, for whoever asks.
        drop(cap);
        let cap = ddi_log::testing::capture("debug");
        replay_checked(
            "1700000000000-1",
            &ReplayCheck {
                matches: true,
                with_record: false,
                problems: Vec::new(),
            },
        );
        let records = cap.take();
        assert_eq!(
            messages(&records),
            [(Level::Debug, "the replay matches its play")]
        );
        assert_eq!(records[0].target, "ddi::replay");
        assert_eq!(text(&records[0], "play").as_deref(), Some("1700000000000-1"));
        assert_eq!(text(&records[0], "with_record").as_deref(), Some("false"));
    }
}
