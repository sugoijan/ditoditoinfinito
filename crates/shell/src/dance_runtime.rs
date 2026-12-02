// SPDX-FileCopyrightText: 2026 すごいジャン <me@sugoijan.dev>
// SPDX-License-Identifier: MIT
//! Song-clock adapter: received chart rows → rolling contacts → prepared poses.
use super::hand::ProceduralPose;
use ddi_hand_plan::RollingPlanner;
use ddi_hand_pose::{DanceRuntime, Model, Plan};
use std::{cell::RefCell, rc::Rc};

/// The bundled hand calibration (763 KB of JSON), read once a thread.
pub(crate) fn bundled_model() -> Rc<Model> {
    thread_local! {
        static MODEL: Rc<Model> = Rc::new(
            Model::load(include_bytes!("../../../assets/hand/model.json"))
                .expect("accepted calibration"),
        );
    }
    MODEL.with(Rc::clone)
}

/// The longest a frame prepares motion, seconds.
const MOST_PER_FRAME: f64 = 0.008;
/// The share of the time between frames preparing motion takes, as much
/// as a frame of 60 Hz spends in 4 ms.
const SHARE: f64 = 0.24;
/// With this much motion ready (seconds) it takes half its share, so the
/// clusters of work when a plan is published spread over more frames.
const AMPLE: f64 = 1.5;
/// With less than this ready it takes twice its share, to the most a frame
/// may: motion running out ends the hand for the play.
const SHORT: f64 = 0.75;

/// What a checkpoint of a stage is first expected to cost, seconds (about
/// twice the mean of the slowest stage natively; learnt from the frames
/// from then on, [`Costs`]).
const FIRST_COST: f64 = 0.000_005;
/// How far one frame moves the expected costs toward what it measured.
const LEARN: f64 = 0.05;
/// The expected cost of a checkpoint stays within these, seconds.
const COST_RANGE: [f64; 2] = [0.000_000_2, 0.002];
/// A clock that has never been seen to move by less than this (seconds)
/// is too coarse to keep the bound by: the work counted keeps it.
const COARSE_CLOCK: f64 = 0.000_25;

/// What a checkpoint of each stage of the planner and the motion's
/// preparation is expected to cost (seconds), learnt from what whole
/// frames of work measured: the bound is kept by work counted against
/// these as well as by the clock, so that a clock as coarse as Firefox's
/// millisecond (which reads 0 for most of a 2 ms share and then jumps)
/// cannot let a frame run on past its share. A frame's measurement
/// moves each stage's cost in proportion to its part of what was
/// expected (`cost *= 1 + LEARN · (measured − expected) / expected`):
/// linear in the measurement, so a coarse clock's readings average out
/// over frames. A clock whose step is longer than the work expected reads
/// 0 nearly always and a whole step now and then, and one such frame
/// moves the costs less by as much as the step is longer
/// (`LEARN · expected / step`): at the full rate the many zeros took a
/// twentieth off each time and the rare step, held to doubling, could
/// not make up for them, so the costs sank and the frames ran several
/// times past their bound.
#[derive(Clone, Debug, Default)]
struct Costs {
    stages: Vec<(&'static str, f64)>,
}

impl Costs {
    fn of(&self, stage: &str) -> f64 {
        self.stages
            .iter()
            .find(|(s, _)| *s == stage)
            .map_or(FIRST_COST, |(_, c)| *c)
    }

    /// A frame did `counts` checkpoints of each stage and measured
    /// `measured` seconds for all of its work, on a clock whose smallest
    /// step seen is `resolution` seconds (infinite before any was).
    fn learn(&mut self, counts: &[(&'static str, u32)], measured: f64, resolution: f64) {
        let expected: f64 = counts.iter().map(|(s, n)| self.of(s) * f64::from(*n)).sum();
        if !(measured.is_finite() && measured >= 0. && expected > 0.) {
            return;
        }
        let learn = LEARN * (expected / resolution).min(1.);
        let factor = (1. + learn * (measured - expected) / expected).clamp(0.5, 2.);
        for (stage, _) in counts {
            let cost = (self.of(stage) * factor).clamp(COST_RANGE[0], COST_RANGE[1]);
            match self.stages.iter_mut().find(|(s, _)| s == stage) {
                Some((_, c)) => *c = cost,
                None => self.stages.push((stage, cost)),
            }
        }
    }
}

/// How long a frame may prepare motion, for a display refreshing every
/// `period` seconds and `ready` seconds of motion ready (none before the
/// first is). It follows the refresh and not the frame just shown: time
/// given to a late frame makes the next one late too.
fn frame_budget(period: f64, ready: Option<f64>) -> f64 {
    let share = match ready {
        Some(r) if r >= AMPLE => SHARE / 2.,
        Some(r) if r < SHORT => SHARE * 2.,
        _ => SHARE,
    };
    (share * period).min(MOST_PER_FRAME)
}

pub struct RuntimePreview {
    model: Rc<Model>,
    mat: ddi_character::appearance::Geometry,
    /// The last sample shown, for the debug state ([`Self::sample_debug`]).
    shown: Option<(f64, ddi_hand_pose::Parameters)>,
    origin: f64,
    duration: f64,
    first_contact: Option<f64>,
    source: Vec<ddi_chart::Note>,
    timing: ddi_chart::TimingMap,
    cursor: usize,
    planner: RollingPlanner,
    planning_ms: f64,
    planning_peak_ms: f64,
    plan: Option<Plan>,
    runtime: Option<DanceRuntime>,
    known: f64,
    certified: f64,
    window: f64,
    error: Option<String>,
    pub payload: Rc<RefCell<ProceduralPose>>,
    last_time: Option<f64>,
    /// The time between frames (seconds), a late frame moving it little.
    period: f64,
    presentation_revisions: usize,
    pub available: bool,
    pub work_ms: f64,
    pub peak_work_ms: f64,
    pub starved_frames: usize,
    pub resets: usize,
    /// What each stage's checkpoint is expected to cost ([`Costs`]), and
    /// the smallest step the clock was seen to take (seconds).
    costs: Costs,
    resolution: f64,
    /// The share of a frame it may take, of its usual
    /// ([`RuntimePreview::set_share`]).
    share: f64,
    /// The last frame's bound and the work expected in it (ms), and over
    /// the play the frames that went past their bound and by how much at
    /// most (ms), by the clock.
    pub bound_ms: f64,
    pub expected_ms: f64,
    pub frames_over: usize,
    pub most_over_ms: f64,
}
impl RuntimePreview {
    /// Bind the notes gameplay judges, after modifiers and song offsets,
    /// as two fingers can press them: at most two at once (`At once: up
    /// to two`) and No Stretch, on a copy of the hand's own. The play itself
    /// judges every note, the hand an autoplay beside it.
    pub fn for_player(player: &ddi_engine::player::Player, layout: &str) -> Result<Self, String> {
        if usize::from(player.lanes()) != ddi_hand_plan::layout_lanes(layout)? {
            return Err("dancing hand layout/lane count mismatch".into());
        }
        let table = &player.ruleset().judge;
        if table.hold_window_seconds() < 0.22
            || table.mine_window_seconds() > 0.09
            || table.max_early() > 0.25
            || table.taps_only
        {
            return Err("dancing hand judge windows are outside supported contact budgets".into());
        }
        let judged = player.judge().notes();
        if judged
            .iter()
            .any(|n| n.judgeable && !n.note.kind.hand_supported())
        {
            return Err(
                "dancing hand supports taps, holds, rolls, mines, shocks and lifts; this chart has other judged note types"
                    .into(),
            );
        }
        let source: Vec<_> = judged
            .iter()
            .filter(|n| n.judgeable)
            .map(|n| n.note.clone())
            .collect();
        let lanes =
            ddi_chart::Layout::builtin(layout).ok_or("dancing hand layout is not built in")?;
        let source = ddi_hand_plan::prepare_notes(&source, &lanes);
        let first = judged
            .iter()
            .filter(|n| n.judgeable)
            .map(|n| n.seconds)
            .reduce(f64::min)
            .ok_or("dancing hand has no judged notes")?;
        // Leave room for the first lift when a chart starts at/before zero.
        // Only coordinates change: music hit times stay exactly as judged.
        let origin = (first - 0.5).min(0.);
        let mut timing = player.timing().clone();
        timing.offset_seconds += origin;
        let duration = player.song_end_time() + 3. - origin;
        if !origin.is_finite() || !duration.is_finite() || duration <= 0. {
            return Err("invalid dancing hand timeline".into());
        }
        let standard = ddi_hand_plan::standard_rules();
        let rules = if standard.iter().any(|(_, t)| t == table) {
            standard
        } else {
            vec![(player.ruleset().id.clone(), table.clone())]
        };
        Self::from_notes(source, timing, 3., origin, duration, layout, rules)
    }
    /// The hand for `notes` on `timing` in built-in layout `layout`
    /// alone, every note judged as the standard rules judge it: a
    /// Settings picture's scene (round PX-C, `crate::hand_scene`), whose
    /// notes are hit on time, as a play's are cut ([`Self::for_player`]).
    pub(crate) fn for_notes(
        notes: &[ddi_chart::Note],
        timing: ddi_chart::TimingMap,
        layout: &str,
    ) -> Result<Self, String> {
        let lanes =
            ddi_chart::Layout::builtin(layout).ok_or("dancing hand layout is not built in")?;
        if lanes.lane_count() != ddi_hand_plan::layout_lanes(layout)? {
            return Err("dancing hand layout/lane count mismatch".into());
        }
        let source = ddi_hand_plan::prepare_notes(notes, &lanes);
        let first = source
            .first()
            .map(|n| timing.seconds_at(n.tick))
            .ok_or("dancing hand has no notes")?;
        let last = source
            .iter()
            .map(|n| timing.seconds_at(n.kind.hold_end().unwrap_or(n.tick)))
            .fold(first, f64::max);
        let origin = (first - 0.5).min(0.);
        let mut timing = timing;
        timing.offset_seconds += origin;
        let duration = last + 3. - origin;
        Self::from_notes(source, timing, 3., origin, duration, layout, ddi_hand_plan::standard_rules())
    }
    fn from_notes(
        source: Vec<ddi_chart::Note>,
        timing: ddi_chart::TimingMap,
        window: f64,
        origin: f64,
        duration: f64,
        layout: &str,
        rules: Vec<(String, ddi_engine::rules::JudgeTable)>,
    ) -> Result<Self, String> {
        let mat = ddi_hand_plan::layout_geometry(layout)?;
        let first_contact = source.first().map(|n| timing.seconds_at(n.tick));
        let planner = RollingPlanner::configured(window, timing.clone(), layout, rules)?;
        let model = bundled_model();
        let q = Plan::empty(duration).seed(&model, 0., None);
        let payload = Rc::new(RefCell::new(ProceduralPose {
            worlds: model.joint_worlds(&q),
            weights: model.morph_weights(&q),
        }));
        Ok(Self {
            model,
            mat,
            shown: None,
            origin,
            duration,
            first_contact,
            source,
            timing,
            cursor: 0,
            planner,
            planning_ms: 0.,
            planning_peak_ms: 0.,
            plan: None,
            runtime: None,
            known: 0.,
            certified: 0.,
            window,
            error: None,
            payload,
            last_time: None,
            period: 1. / 120.,
            presentation_revisions: 0,
            available: false,
            work_ms: 0.,
            peak_work_ms: 0.,
            starved_frames: 0,
            resets: 0,
            costs: Costs::default(),
            resolution: f64::INFINITY,
            share: 1.,
            bound_ms: 0.,
            expected_ms: 0.,
            frames_over: 0,
            most_over_ms: 0.,
        })
    }
    /// The share of each frame's time the hand may prepare in, of its
    /// usual (1; a play running late with the hand on gives it half,
    /// `ddi_session::hand_load`). Only how fast it prepares changes,
    /// never what.
    pub fn set_share(&mut self, share: f64) {
        self.share = share.clamp(0., 1.);
    }
    /// The stage whose checkpoint comes next.
    fn stage_now(&self) -> &'static str {
        match self.planner.stage() {
            "idle" => self.runtime.as_ref().map_or("idle", |r| r.stage()),
            stage => stage,
        }
    }
    pub fn mat(&self) -> ddi_character::appearance::Geometry {
        self.mat
    }
    pub fn start_preloaded(&mut self) {
        self.last_time = None;
    }
    pub fn failure(&self) -> Option<&str> {
        self.error.as_deref().or_else(|| {
            self.runtime
                .as_ref()?
                .report
                .failure
                .as_ref()
                .map(|f| f.reason)
        })
    }
    pub fn origin(&self) -> f64 {
        self.origin
    }

    /// The play stepped down to an easier chart (a match's "At zero
    /// life: Step down"): the hand plays out the notes its planner was
    /// given already (an autoplay's, never judged) and then rests to the
    /// end of the stage, its planner told nothing more comes. It does not
    /// play the new chart: given the new chart's notes from the boundary
    /// (the step-down round's first way), its motion preparation failed
    /// on the way to the first new contact now and then (`floor_penetration`
    /// in the desktop's offscreen stage at eight frames a second, about
    /// three runs in four; never at 60 or 120, nor at 8 in the shell's
    /// test), and a failed hand hides for the rest of the play. Playing
    /// the new chart as a fresh preparation from a rest is left for a
    /// later round (`docs/plans/multiplayer-prototype-progress.md`, "Step
    /// down", "Not done"). The planning cursor and every published
    /// contact stay as they are.
    pub fn step_down(&mut self) {
        self.source.truncate(self.cursor);
    }
    pub fn duration(&self) -> f64 {
        self.duration
    }
    fn receive(&mut self, now: f64) {
        let known = (now + self.window).min(self.duration);
        let start = self.cursor;
        while self.cursor < self.source.len()
            && self.timing.seconds_at(self.source[self.cursor].tick) <= known
        {
            self.cursor += 1;
        }
        if let Err(e) = self.planner.push(
            now,
            &self.source[start..self.cursor],
            known,
            self.cursor == self.source.len(),
        ) {
            self.error = Some(e);
            return;
        }
        // General play has not adopted the effective input yet. This fixed-chart
        // preview must judge exactly what it plans, including ongoing holds.
        if self.planner.report.removed > 0 {
            self.error = Some("planned input differs from the chart gameplay judges".into());
            return;
        }
        self.planner.request(now);
    }
    fn request_motion(&mut self, now: f64) {
        if let (Some(r), Some(p)) = (&mut self.runtime, &self.plan) {
            r.request_bounded(
                p,
                now,
                self.known,
                self.certified,
                self.known >= self.duration,
            );
        }
    }
    /// One checkpoint begun at `began`: when it ended, or `None` if there
    /// was nothing to do or it failed.
    fn step(&mut self, now: f64, began: f64, clock: &dyn Fn() -> f64) -> Option<f64> {
        if self.planner.stage() != "idle" {
            let search = self.planner.stage() == "search";
            self.planner.step();
            let ended = clock();
            let elapsed = ended - began;
            if search {
                self.planner.charge_search(elapsed);
            }
            if elapsed.is_finite() && elapsed >= 0. {
                self.planning_ms += elapsed * 1000.;
                self.planning_peak_ms = self.planning_peak_ms.max(elapsed * 1000.);
            }
            if let Some(e) = &self.planner.report.failure {
                self.error = Some(e.clone());
                self.available = false;
                return None;
            }
            if let Some(publication) = self.planner.take_publication() {
                match publication.plan.pose_plan() {
                    Ok(mut plan) => {
                        // The audio/motion endpoint is metadata; only received
                        // heads and declared hold obligations enter this plan.
                        plan.center_contacts(self.plan.as_ref().map(|old| (old, self.certified)));
                        plan.duration = self.duration;
                        plan.rebuild_edges();
                        self.known = publication.known_until;
                        self.certified = publication.certified_until;
                        if self.runtime.is_none() {
                            self.runtime =
                                Some(DanceRuntime::new(&self.model, &plan, self.window).unwrap());
                        }
                        self.plan = Some(plan);
                        self.request_motion(now);
                    }
                    Err(e) => {
                        self.error = Some(e);
                        self.available = false;
                        return None;
                    }
                }
            }

            return Some(ended);
        }

        let worked = self
            .runtime
            .as_mut()
            .is_some_and(|r| r.step(&self.model, now));
        worked.then(clock)
    }
    pub fn prepare(&mut self, time: f64, clock: &dyn Fn() -> f64) {
        self.work_ms = 0.;
        if !time.is_finite() || self.error.is_some() {
            return;
        }
        let ready = self.runtime.as_ref().is_some_and(|r| r.report.ready);
        let timeline = time.clamp(0., self.duration);
        if let Some(last) = self.last_time {
            if (time - last).abs() > self.window {
                self.reject_seek();
                return;
            }
            if time <= last && ready {
                // Display predictions can revise an upcoming refresh slightly
                // backwards. Sample its exact already-checked pose, without
                // rewinding received notes, committed contacts or preparation.
                if self.runtime.as_ref().unwrap().pose(timeline).is_none() {
                    self.reject_seek();
                    return;
                }
                self.presentation_revisions += usize::from(time < last);
                self.present(time, timeline);
                return;
            }
            if time < last - 1e-6 {
                self.reject_seek();
                return;
            }
            if time == last && time >= 0. {
                return;
            }
        }
        let delta = self.last_time.map_or(1. / 60., |v| (time - v).max(0.));
        self.last_time = Some(time);
        // No output prefix exists during bootstrap. Prepare its fixed first
        // window deterministically; the first actual contact is the deadline.
        let now = if ready { timeline } else { 0. };
        if delta > 0. {
            self.period += (delta.min(self.period * 1.25) - self.period) * 0.05;
        }
        let ahead = self
            .runtime
            .as_ref()
            .filter(|r| r.report.ready)
            .map(|r| r.report.covered_until - now);
        let budget = (frame_budget(self.period, ahead) * if self.window < 3. { 2. } else { 1. })
            .min(MOST_PER_FRAME)
            * self.share;
        self.bound_ms = budget * 1000.;
        let start = clock();
        if start.is_finite() {
            self.receive(now);
            if self.error.is_some() {
                self.available = false;
                return;
            }
            self.request_motion(now);

            // One read a pass: each checkpoint begins when the last one
            // ended, and only where the clock leaves room for it, and on
            // a coarse clock the work counted too (the first always: the
            // hand moves on).
            let mut at = clock();
            let coarse = self.resolution > COARSE_CLOCK;
            let mut expected = 0f64;
            let mut counts: Vec<(&'static str, u32)> = Vec::new();
            for _ in 0..100000 {
                let elapsed = at - start;
                if !(elapsed >= 0. && elapsed < budget) {
                    break;
                }
                let stage = self.stage_now();
                let cost = self.costs.of(stage);
                if coarse && !counts.is_empty() && expected.max(elapsed) + cost > budget {
                    break;
                }
                let Some(ended) = self.step(now, at, clock) else {
                    break;
                };
                if ended > at {
                    self.resolution = self.resolution.min(ended - at);
                }
                expected += cost;
                match counts.iter_mut().find(|(s, _)| *s == stage) {
                    Some((_, n)) => *n += 1,
                    None => counts.push((stage, 1)),
                }
                at = ended;
            }
            let elapsed = clock() - start;
            if elapsed.is_finite() {
                self.costs.learn(&counts, elapsed, self.resolution);
                self.expected_ms = expected * 1000.;
                self.work_ms = elapsed.max(0.) * 1000.;
                self.peak_work_ms = self.peak_work_ms.max(self.work_ms);
                if budget > 0. && elapsed > budget {
                    self.frames_over += 1;
                    self.most_over_ms = self.most_over_ms.max((elapsed - budget) * 1000.);
                }
            }
        }

        if !self.runtime.as_ref().is_some_and(|r| r.report.ready)
            && self.first_contact.is_some_and(|t| timeline >= t)
        {
            self.error = Some("initial hand motion missed its first contact deadline".into());
            self.available = false;
            return;
        }
        self.present(time, timeline);
    }
    fn reject_seek(&mut self) {
        self.error = Some("restart play after a seek in rolling contact preview".into());
        self.available = false;
        self.resets += 1;
    }
    fn present(&mut self, time: f64, timeline: f64) {
        let Some(runtime) = &self.runtime else {
            return;
        };
        let pose = runtime.pose(timeline);
        self.available = pose.is_some() && runtime.report.failure.is_none() && self.error.is_none();
        if pose.is_none() && runtime.report.ready && time >= 0. {
            self.starved_frames += 1;
        }
        if let Some(pose) = pose {
            let mut payload = self.payload.borrow_mut();
            payload.worlds = self.model.joint_worlds(&pose);
            payload.weights = self.model.morph_weights(&pose);
            self.shown = Some((timeline, pose));
        }
    }
    /// The last sample shown against its targets, worked out when the
    /// debug state is read rather than every frame.
    pub fn sample_debug(&self) -> serde_json::Value {
        let (Some((timeline, pose)), Some(runtime), Some(plan)) =
            (&self.shown, &self.runtime, &self.plan)
        else {
            return serde_json::Value::Null;
        };
        let geometry = self.model.geometry(pose);
        let targets = plan.targets(*timeline);
        serde_json::json!({"time":timeline,"stream":runtime.stream_at(*timeline),"parameters":pose,"targets":targets.tips,"contact":targets.contact,"actual":geometry.tips,"knuckle_mm":geometry.knuckles})
    }
    pub fn debug(&self) -> serde_json::Value {
        let report = self
            .runtime
            .as_ref()
            .map(|r| r.report.clone())
            .unwrap_or_default();
        let p = &self.planner.report;
        let planning_report=p.last.as_ref().map(|r|serde_json::json!({"status":r.status,"search_seconds":r.search_seconds,"checkpoints":r.checkpoints,"reason":r.reason,"judge":r.judge,"attempts":r.attempts}));
        serde_json::json!({"target_policy":"tile-centers-with-shared-slots","origin":self.origin,"duration":self.duration,"source_notes":self.source.len(),"window":self.window,"stage":if self.planner.stage()=="idle" {self.runtime.as_ref().map_or("idle",|r|r.stage())}else{self.planner.stage()},"available":self.available,
            "headroom":report.covered_until-self.last_time.unwrap_or(0.).max(0.),"work_ms":self.work_ms,"peak_work_ms":self.peak_work_ms,"starved_frames":self.starved_frames,"bound":{"share":self.share,"clock_resolution_ms":self.resolution*1000.,"bound_ms":self.bound_ms,"expected_ms":self.expected_ms,"frames_over":self.frames_over,"most_over_ms":self.most_over_ms,"costs_us":self.costs.stages.iter().map(|(s,c)|(s.to_string(),c*1e6)).collect::<std::collections::BTreeMap<_,_>>()},"presentation_revisions":self.presentation_revisions,"resets":self.resets,"report":report,"error":self.error,
            "planner":{"source":"chart","mode":"rolling","window":self.window,"stage":self.planner.stage(),"known_until":p.known_until,"certified_until":p.certified_until,
                "publications":p.publications,"checkpoints":p.checkpoints,"peak_retained":p.peak_retained,"removed_notes":p.removed,"received_notes":p.received,
                "events":p.committed_heads,"holds":p.committed_holds,"active_ms":self.planning_ms,"peak_checkpoint_ms":self.planning_peak_ms,"report":planning_report,"at_once":"two","failure":p.failure}})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn a_frames_budget_follows_the_refresh_and_what_is_ready() {
        let refresh = 1. / 120.;
        // Nothing ready yet, and the middle of the range: the share.
        assert!((frame_budget(refresh, None) - 0.002).abs() < 1e-12);
        assert!((frame_budget(refresh, Some(1.)) - 0.002).abs() < 1e-12);
        // Plenty ready: half; running out: twice.
        assert!((frame_budget(refresh, Some(2.)) - 0.001).abs() < 1e-12);
        assert!((frame_budget(refresh, Some(0.5)) - 0.004).abs() < 1e-12);
        // Never over a frame's most, however slow the display.
        assert_eq!(frame_budget(1. / 30., Some(0.5)), MOST_PER_FRAME);
    }

    fn ordinary_song(offset: f64) -> ddi_chart::Song {
        ddi_chart::formats::sm::parse_sm(&format!("#TITLE:Ordinary four-panel;#OFFSET:{offset};#BPMS:0=120,12=150;#STOPS:8=0.25;#NOTES:dance-single::Medium:5:0,0,0,0,0:\n1000\n0100\n0010\n0001,\n1100\n0011\n2000\n0000,\n0000\n0001\n3000\n0111,\n1111\n0100\n0001\n1000;" )).unwrap()
    }

    /// A play of every note, as the game plays one beside the hand.
    fn ordinary_player(
        song: &ddi_chart::Song,
        turn: ddi_engine::Turn,
    ) -> ddi_engine::player::Player {
        ddi_engine::player::Player::new(
            song,
            0,
            ddi_engine::rules::presets::itg(),
            ddi_engine::player::PlayOptions {
                transform: ddi_engine::TransformOptions {
                    turn,
                    ..Default::default()
                },
                seed: 73,
                ..Default::default()
            },
        )
    }

    #[test]
    fn ordinary_charts_keep_judged_times_and_contacts_with_turns_offsets_and_immediate_notes() {
        for (layout, offset, turn) in [
            ("dance-double", 0., ddi_engine::Turn::Off),
            ("dance-double", 0.3, ddi_engine::Turn::Mirror),
            ("dance-double", -3.1, ddi_engine::Turn::Off),
            ("dance-double", -3.1, ddi_engine::Turn::Mirror),
            ("dance-double", -0.5, ddi_engine::Turn::Shuffle),
            ("dance-single", 0., ddi_engine::Turn::Off),
            ("dance-single", -1.5, ddi_engine::Turn::Mirror),
            ("dance-single", 0.3, ddi_engine::Turn::Shuffle),
            ("pump-halfdouble", 0., ddi_engine::Turn::Off),
            ("pump-halfdouble", 0.3, ddi_engine::Turn::Mirror),
            ("pump-halfdouble", -3.1, ddi_engine::Turn::Mirror),
            ("pump-double", 0., ddi_engine::Turn::Off),
            ("pump-double", 0.3, ddi_engine::Turn::Mirror),
            ("pump-double", -0.5, ddi_engine::Turn::Shuffle),
            ("pump-single", 0., ddi_engine::Turn::Off),
            ("pump-single", 0.3, ddi_engine::Turn::Mirror),
            ("danoni-7", 0., ddi_engine::Turn::Off),
            ("danoni-7", 0.3, ddi_engine::Turn::Mirror),
            ("techno-single8", 0., ddi_engine::Turn::Off),
            ("techno-single8", 0.3, ddi_engine::Turn::Mirror),
            ("techno-single8", -0.5, ddi_engine::Turn::Left),
            ("danoni-9A", 0., ddi_engine::Turn::Off),
            ("danoni-9A", 0.3, ddi_engine::Turn::Mirror),
            ("danoni-9A", -3.1, ddi_engine::Turn::Off),
            ("danoni-9B", 0., ddi_engine::Turn::Off),
            ("danoni-9B", 0.3, ddi_engine::Turn::Mirror),
        ] {
            let song = if matches!(layout, "pump-halfdouble" | "pump-double") {
                let mut song = ddi_chart::formats::sm::parse_sm(
                    "#BPMS:0=120;#NOTES:pump-double::Medium:5:0,0,0,0,0:1000000000;",
                )
                .unwrap();
                song.timing.offset_seconds = offset;
                song.charts[0].layout = layout.into();
                let panels = ddi_hand_plan::layout_panels(layout).unwrap();
                let mut notes = Vec::new();
                let mut add = |tick, p, kind| {
                    notes.push(ddi_chart::Note::new(
                        ddi_chart::Tick(tick),
                        panels.iter().position(|v| *v == p).unwrap() as u8,
                        kind,
                    ))
                };
                for (i, p) in [5, 9, 10, 14, 16, 3].into_iter().enumerate() {
                    add(i as i64 * 72, p, ddi_chart::NoteKind::Tap);
                }
                add(432, 5, ddi_chart::NoteKind::Tap);
                add(432, 14, ddi_chart::NoteKind::Tap);
                add(
                    528,
                    14,
                    ddi_chart::NoteKind::HoldHead {
                        end: ddi_chart::Tick(816),
                    },
                );
                add(624, 5, ddi_chart::NoteKind::Tap);
                add(720, 9, ddi_chart::NoteKind::Tap);
                add(912, 5, ddi_chart::NoteKind::Tap);
                if layout == "pump-double" {
                    for (i, p) in [1, 7, 18, 12].into_iter().enumerate() {
                        add(1008 + i as i64 * 72, p, ddi_chart::NoteKind::Tap);
                    }
                }
                notes.sort_by_key(|n| (n.tick, n.lane));
                song.charts[0].notes = notes;
                song
            } else if layout == "danoni-9A" {
                ddi_chart::formats::sm::parse_sm(&format!("#TITLE:Ordinary 9A;#OFFSET:{offset};#BPMS:0=120;#NOTES:danoni-9A::Medium:5:0,0,0,0,0:\n100010000\n010000000\n001000000\n000100000,\n000010001\n000001000\n000000100\n000000010,\n000020000\n000001000\n000000100\n000000001,\n000030000\n000010000\n0000M0000\n000010000;")).unwrap()
            } else if layout == "dance-double" {
                ddi_chart::formats::sm::parse_sm(&format!("#TITLE:Ordinary double;#OFFSET:{offset};#BPMS:0=120,12=150;#STOPS:8=0.25;#NOTES:dance-double::Medium:5:0,0,0,0,0:\n10000000\n00010000\n00001000\n00000001,\n00000010\n00000100\n00010000\n10000000,\n00020000\n00001000\n00000010\n00000100,\n00030000\n00000001\n00010000\n10000000;")).unwrap()
            } else if layout == "pump-single" {
                ddi_chart::formats::sm::parse_sm(&format!("#TITLE:Ordinary Pump;#OFFSET:{offset};#BPMS:0=120,12=150;#STOPS:8=0.25;#NOTES:pump-single::Medium:5:0,0,0,0,0:\n10000\n01000\n00100\n00010,\n00001\n10010\n01001\n00100,\n10010\n01001\n00100\n00001,\n10000\n01000\n00010\n00001;")).unwrap()
            } else if layout == "danoni-7" {
                ddi_chart::formats::sm::parse_sm(&format!("#TITLE:Ordinary seven-key;#OFFSET:{offset};#BPMS:0=120,12=150;#STOPS:8=0.25;#NOTES:danoni-7::Medium:5:0,0,0,0,0:\n1000000\n0100000\n0010000\n0001000,\n0000100\n0000010\n0000001\n0001000,\n0100010\n1000001\n0002000\n0000000,\n0000000\n0010000\n0003000\n1000100;")).unwrap()
            } else if layout == "techno-single8" {
                ddi_chart::formats::sm::parse_sm(&format!("#TITLE:Ordinary Techno;#OFFSET:{offset};#BPMS:0=120,12=150;#STOPS:8=0.25;#NOTES:techno-single8::Medium:5:0,0,0,0,0:\n10000000\n01000000\n00100000\n00010000,\n00001000\n00000100\n00000010\n00000001,\n10000100\n00100001\n02000000\n00000000,\n00000000\n00010000\n03000000\n00001010;")).unwrap()
            } else if layout == "danoni-9B" {
                ddi_chart::formats::sm::parse_sm(&format!("#TITLE:Ordinary nine-key;#OFFSET:{offset};#BPMS:0=120,12=150;#STOPS:8=0.25;#NOTES:danoni-9B::Medium:5:0,0,0,0,0:\n100000000\n010000000\n001000000\n000100000,\n000010000\n000001000\n000000100\n000000010,\n000000001\n100000001\n001000100\n020000000,\n000000000\n000100000\n030000000\n000001010;")).unwrap()
            } else {
                ordinary_song(offset)
            };
            let player = ordinary_player(&song, turn);
            let mut r = RuntimePreview::for_player(&player, layout).unwrap();
            let rendered =
                (ddi_hand_plan::layout_geometry(layout).unwrap().pads() == 2).then(|| {
                    let a = ddi_character::Character::load(ddi_character::HAND_MODEL).unwrap();
                    let pose = a.new_pose();
                    (a, pose)
                });
            let mut rendered = rendered;
            // The hand caps its own copy; gameplay keeps every judged note.
            let judged = player.judge().notes();
            assert_eq!(judged.len(), song.charts[0].notes.len());
            assert!(r.source.len() <= judged.len());
            let expected: Vec<_> = judged
                .iter()
                .filter(|n| r.source.contains(&n.note))
                .collect();
            assert_eq!(
                r.source,
                expected.iter().map(|n| n.note.clone()).collect::<Vec<_>>()
            );
            let expected = expected
                .into_iter()
                .filter(|n| {
                    !matches!(
                        n.note.kind,
                        ddi_chart::NoteKind::Mine | ddi_chart::NoteKind::Shock
                    )
                })
                .collect::<Vec<_>>();
            assert_eq!(r.window, 3.);
            if layout == "dance-single" {
                assert!(r.source.len() < song.charts[0].notes.len());
            }
            let ticks = Cell::new(0.);
            let clock = || {
                let t = ticks.get();
                ticks.set(t + 0.0000005);
                t
            };
            let mut checked = 0;
            let duration = r.duration;
            for frame in -240..=(duration * 120.).ceil() as i32 {
                let local = (f64::from(frame) / 120.).min(duration);
                r.prepare(local, &clock);
                assert!(
                    r.failure().is_none(),
                    "{layout}/{offset}/{turn:?} at {local}: {}",
                    r.debug()
                );
                if local < 0. {
                    continue;
                }
                assert!(
                    r.available,
                    "{layout}/{offset}/{turn:?} at {local}: {}",
                    r.debug()
                );
                while checked < expected.len() && expected[checked].seconds - r.origin <= local {
                    let n = &expected[checked];
                    let time = n.seconds - r.origin;
                    let plan = r.plan.as_ref().unwrap();
                    let e = plan
                        .events
                        .iter()
                        .find(|e| {
                            e.tick == n.note.tick.0
                                && ddi_dance_mat::MatLayout::from_id(layout)
                                    .unwrap()
                                    .targets(usize::from(n.note.lane))
                                    .iter()
                                    .any(|tile| tile.id() == e.panel)
                        })
                        .expect("same played event");
                    assert!((e.time + r.origin - n.seconds).abs() < 1e-9);
                    let sample = r
                        .runtime
                        .as_ref()
                        .unwrap()
                        .sample(time)
                        .expect("prepared exact head");
                    let g = r.model.geometry(&sample.pose);
                    let d = e.foot.index();
                    assert!(g.tips[d][2].abs() <= 0.25, "{time}: {:?}", g.tips[d]);
                    let target = plan.targets(time).tips[d];
                    assert!(
                        (0..3)
                            .map(|k| (g.tips[d][k] - target[k]).powi(2))
                            .sum::<f64>()
                            .sqrt()
                            <= 2.
                    );
                    if let Some((asset, pose)) = &mut rendered {
                        asset
                            .pose_from_joints(
                                &r.model.joint_worlds(&sample.pose),
                                &r.model.morph_weights(&sample.pose),
                                pose,
                            )
                            .unwrap();
                        let contacts = asset.contacts(pose);
                        let mut lights = ddi_character::appearance::ContactLights::default();
                        lights.update_on(r.mat(), time as f32, &contacts);
                        let slot = (0..18)
                            .find(|&i| {
                                ddi_character::appearance::physical_tile(r.mat(), i)
                                    .unwrap()
                                    .id()
                                    == e.panel
                            })
                            .unwrap();
                        assert!(
                            lights.values[slot] > 0.,
                            "{layout} {turn:?} at {time} panel {}: {contacts:?}",
                            e.panel
                        );
                    }
                    checked += 1;
                }
            }
            assert_eq!(checked, expected.len());
            assert_eq!(r.planner.report.removed, 0);
            assert_eq!(r.starved_frames, 0);
            assert_eq!(r.runtime.as_ref().unwrap().report.guide_late_jobs, 0);
        }
    }

    #[test]
    fn presentation_revisions_sample_prepared_motion_without_rewinding_work() {
        let song = ordinary_song(-1.);
        let player = ordinary_player(&song, ddi_engine::Turn::Off);
        let mut r = RuntimePreview::for_player(&player, "dance-single").unwrap();
        let ticks = Cell::new(0.);
        let clock = || {
            let t = ticks.get();
            ticks.set(t + 0.0000005);
            t
        };
        for _ in 0..2000 {
            r.prepare(-1., &clock);
            if r.available {
                break;
            }
        }
        assert!(r.available);
        r.start_preloaded();
        // The revision may happen during the audio countdown, before the hand
        // would otherwise appear in the first active song frame.
        r.prepare(-0.5, &clock);
        r.prepare(-0.5001, &clock);
        assert!(r.available && r.failure().is_none(), "{}", r.debug());
        assert_eq!(r.last_time, Some(-0.5));
        for frame in 0..=360 {
            let time = frame as f64 / 120.;
            r.prepare(time, &clock);
            assert!(r.available && r.failure().is_none(), "{}", r.debug());
            if frame < 2 {
                continue;
            }
            // A warm desktop pacer can revise its next refresh backwards by
            // a fraction of a millisecond, without seeking the audio clock.
            let revised = time - 0.0001;
            let expected = r.runtime.as_ref().unwrap().sample(revised).unwrap().pose;
            let checkpoints = r.runtime.as_ref().unwrap().report.checkpoints;
            let contacts = r.planner.report.checkpoints;
            let work = ticks.get();
            r.prepare(revised, &clock);
            assert!(r.failure().is_none(), "{}", r.debug());
            assert!(r.available);
            assert_eq!(r.last_time, Some(time));
            assert_eq!(r.runtime.as_ref().unwrap().report.checkpoints, checkpoints);
            assert_eq!(r.planner.report.checkpoints, contacts);
            assert_eq!(ticks.get(), work, "resampling must do no preparation");
            assert_eq!(r.payload.borrow().worlds, r.model.joint_worlds(&expected));
            // Repeating the high-water timestamp must restore its exact pose.
            let expected = r.runtime.as_ref().unwrap().sample(time).unwrap().pose;
            r.prepare(time, &clock);
            assert_eq!(r.payload.borrow().worlds, r.model.joint_worlds(&expected));
        }
        // Even a rewind shorter than the three-second window is rejected
        // once its pose is outside the retained, checked output.
        assert!(r.runtime.as_ref().unwrap().sample(0.1).is_none());
        r.prepare(0.1, &clock);
        assert!(r.failure().unwrap().contains("seek"));
    }

    #[test]
    fn ordinary_adapter_checks_rolls_layout_and_judges_and_caps_its_own_copy() {
        let mut song = ordinary_song(0.);
        let p = ordinary_player(&song, ddi_engine::Turn::Off);
        assert!(RuntimePreview::for_player(&p, "dance-couple").is_err());
        song.charts[0].notes[0].kind = ddi_chart::NoteKind::RollHead {
            end: ddi_chart::Tick(384),
        };
        let p = ordinary_player(&song, ddi_engine::Turn::Off);
        // The play judges every note; the hand plays them up to two at
        // once, the copy a capped play would judge.
        let r = RuntimePreview::for_player(&p, "dance-single").unwrap();
        assert!(p.judge().notes().len() > r.source.len());
        let mut options = *p.options();
        options.transform.at_once = ddi_engine::AtOnce::Two;
        let capped =
            ddi_engine::player::Player::new(&song, 0, ddi_engine::rules::presets::itg(), options);
        assert_eq!(
            r.source,
            capped
                .judge()
                .notes()
                .iter()
                .map(|n| n.note.clone())
                .collect::<Vec<_>>()
        );
        let mut rules = ddi_engine::rules::presets::itg();
        rules.judge.hold_window = 0.01;
        let p = ddi_engine::player::Player::new(&song, 0, rules, *p.options());
        assert!(RuntimePreview::for_player(&p, "dance-single").is_err());
    }

    #[test]
    fn initial_preparation_has_a_contact_deadline_without_a_published_prefix() {
        let song = ordinary_song(0.);
        let player = ordinary_player(&song, ddi_engine::Turn::Off);
        let mut r = RuntimePreview::for_player(&player, "dance-single").unwrap();
        let ticks = Cell::new(0.);
        let clock = || {
            let t = ticks.get();
            ticks.set(t + 0.01);
            t
        };
        r.prepare(0.4, &clock);
        assert!(r.failure().is_none());
        assert!(!r.available);
        r.prepare(0.51, &clock);
        assert!(r.failure().unwrap().contains("first contact deadline"));
        assert!(!r.available);
    }

    #[test]
    fn frozen_prestart_resumes_preparation_without_advancing_or_missing_contacts() {
        let song = ordinary_song(0.);
        let player = ordinary_player(&song, ddi_engine::Turn::Shuffle);
        let mut r = RuntimePreview::for_player(&player, "dance-single").unwrap();
        let ticks = Cell::new(0.);
        let clock = || {
            let t = ticks.get();
            ticks.set(t + 0.00005);
            t
        };
        for _ in 0..2000 {
            r.prepare(-1., &clock);
            assert!(r.failure().is_none(), "{}", r.debug());
            if r.available {
                break;
            }
        }
        assert!(r.available, "{}", r.debug());
        let before = r.runtime.as_ref().unwrap().sample(0.).unwrap().pose;
        let publications = r.runtime.as_ref().unwrap().report.publications;
        r.start_preloaded();
        // An audio countdown can begin earlier than the frozen preparation time.
        r.prepare(-2., &clock);
        assert!(r.available && r.failure().is_none(), "{}", r.debug());
        assert_eq!(r.runtime.as_ref().unwrap().sample(0.).unwrap().pose, before);
        assert_eq!(
            r.runtime.as_ref().unwrap().report.publications,
            publications
        );
        assert_eq!(r.starved_frames, 0);
        assert_eq!(r.resets, 0);
    }

    /// The bound is kept on a clock as coarse as Firefox's (whole
    /// milliseconds): each checkpoint costs 4 µs of the test's own time,
    /// the clock reads it floored to the millisecond, and from the first
    /// few frames on no frame's work goes past its bound by more than a
    /// checkpoint or two, where the clock alone let it run on to the next
    /// millisecond (half again the share at 120 Hz). The hand keeps up
    /// over the dense chart all the same, and at half its share too.
    #[test]
    fn the_bound_holds_on_a_millisecond_clock() {
        for share in [1., 0.5] {
            let (song, chart) = dense_chart();
            let player = ddi_engine::player::Player::new(
                &song,
                chart,
                ddi_engine::rules::ddi::ruleset(&ddi_engine::rules::ddi::DdiOptions::default()),
                Default::default(),
            );
            let mut r = RuntimePreview::for_player(&player, "dance-single").unwrap();
            let truth = Cell::new(0f64);
            let clock = || {
                let t = truth.get();
                truth.set(t + 0.000_004);
                (t * 1000.).floor() / 1000.
            };
            for _ in 0..20_000 {
                r.prepare(-1., &clock);
                if r.available || r.failure().is_some() {
                    break;
                }
            }
            assert!(r.available, "{}", r.debug());
            r.start_preloaded();
            r.set_share(share);
            let mut worst = 0f64;
            let mut over = 0;
            let frames = (player.song_end_time() * 120.).ceil() as i32;
            for frame in 0..=frames {
                let before = truth.get();
                r.prepare(f64::from(frame) / 120. - r.origin, &clock);
                assert!(r.failure().is_none(), "{share} at {frame}: {}", r.debug());
                assert!(r.available, "{share} at {frame}: {}", r.debug());
                if frame >= 60 {
                    let spent = truth.get() - before - r.bound_ms / 1000.;
                    worst = worst.max(spent);
                    over += usize::from(spent > 0.000_1);
                }
            }
            assert_eq!(r.starved_frames, 0);
            // A checkpoint's reads past the bound at most, and in few
            // frames (the costs learnt from millisecond readings jitter).
            assert!(worst < 0.000_25, "{share}: {} ms past", worst * 1000.);
            assert!(over * 50 < frames as usize, "{share}: {over} of {frames}");
        }
    }

    /// A song longer than an hour, at the planner alone (its clock may
    /// jump ahead over an empty field, a play's may not): every plan it
    /// publishes around and past the hour is a plan the motion takes.
    #[test]
    fn the_planner_publishes_plans_past_the_first_hour() {
        let song = ordinary_song(-3594.);
        let player = ordinary_player(&song, ddi_engine::Turn::Off);
        let mut r = RuntimePreview::for_player(&player, "dance-single").unwrap();
        let (mut published, mut longest) = (0, 0f64);
        let mut now = 0.;
        while now < r.duration {
            r.receive(now);
            assert!(r.error.is_none(), "at {now}: {:?}", r.error);
            for _ in 0..1_000_000 {
                if r.planner.stage() == "idle" {
                    break;
                }
                r.planner.step();
            }
            assert!(r.planner.report.failure.is_none(), "at {now}");
            if let Some(publication) = r.planner.take_publication() {
                let plan = publication.plan.pose_plan();
                assert!(plan.is_ok(), "at {now}: {:?}", plan.err());
                published += 1;
                longest = longest.max(plan.unwrap().duration);
            }
            now = if now < 3590. { 3590. } else { now + 0.25 };
        }
        assert!(published > 20 && longest > 3600., "{published} {longest}");
        assert_eq!(r.cursor, r.source.len());
    }

    /// A song longer than an hour: the hand plays on past it. A rolling
    /// publication's plan runs to what the planner knows of the song,
    /// which no plan file's limit of an hour holds (the hand used to fade
    /// out three seconds before the hour, "plan limits"). The chart's
    /// notes sit around the hour, the frames before them 8 a second
    /// over an empty field. Run by hand: an hour of an idle hand's motion
    /// takes about a minute to prepare unoptimized.
    #[test]
    #[ignore = "slow: an hour of the hand's motion"]
    fn the_hand_plays_on_past_the_first_hour() {
        let song = ordinary_song(-3594.);
        let player = ordinary_player(&song, ddi_engine::Turn::Off);
        assert!(player.song_end_time() > 3600.5);
        let mut r = RuntimePreview::for_player(&player, "dance-single").unwrap();
        let ticks = Cell::new(0.);
        let clock = || {
            let t = ticks.get();
            ticks.set(t + 0.000_000_5);
            t
        };
        for _ in 0..200_000 {
            r.prepare(-1., &clock);
            if r.available || r.failure().is_some() {
                break;
            }
        }
        assert!(r.available, "{}", r.debug());
        r.start_preloaded();
        let mut t = 0.;
        while t < player.song_end_time() + 1. {
            r.prepare(t - r.origin, &clock);
            assert!(r.failure().is_none(), "at {t}: {}", r.debug());
            assert!(r.available, "at {t}: {}", r.debug());
            t += if t < 3585. { 1. / 8. } else { 1. / 120. };
        }
        assert_eq!(r.starved_frames, 0);
        assert!(r.plan.as_ref().unwrap().duration > 3600.);
    }

    /// A mine in a held lane, then a jump while the hold still runs: the
    /// hand's copy of the chart (cut once, whole) keeps both of the
    /// jump's taps, since StepMania's cut counts a lane as held only
    /// while the hold is the lane's latest note, and the planner's cut of
    /// each push has to see the same (it used to count the hold still,
    /// take a tap out and stop the hand: "planned input differs from the
    /// chart gameplay judges").
    #[test]
    fn a_mine_in_a_held_lane_before_a_jump_cuts_alike_in_every_push() {
        let song = ddi_chart::formats::sm::parse_sm(
            "#TITLE:Mine in a hold;#OFFSET:0;#BPMS:0=120;#NOTES:dance-single::Medium:5:0,0,0,0,0:\n2000\n0000\n0000\n0000,\n0000\n0000\n0000\n0000,\n0000\n0000\nM000\n0000,\n0000\n0000\n0000\n0110,\n0000\n0000\n0000\n0000,\n3000\n0000\n0000\n0001;",
        )
        .unwrap();
        let player = ordinary_player(&song, ddi_engine::Turn::Off);
        let mut r = RuntimePreview::for_player(&player, "dance-single").unwrap();
        // The whole-chart cut kept every note.
        assert_eq!(r.source.len(), 5);
        let ticks = Cell::new(0.);
        let clock = || {
            let t = ticks.get();
            ticks.set(t + 0.000_000_5);
            t
        };
        for _ in 0..200_000 {
            r.prepare(-1., &clock);
            if r.available || r.failure().is_some() {
                break;
            }
        }
        assert!(r.available, "{}", r.debug());
        r.start_preloaded();
        let frames = (player.song_end_time() * 120.).ceil() as i32;
        for frame in 0..=frames {
            r.prepare(f64::from(frame) / 120. - r.origin, &clock);
            assert!(r.failure().is_none(), "at frame {frame}: {}", r.debug());
            assert!(r.available, "at frame {frame}: {}", r.debug());
        }
        assert_eq!(r.planner.report.removed, 0);
        assert_eq!(r.planner.report.received, 5);
    }

    /// On a clock that only moves every 100 ms (a browser with its timer's
    /// precision much reduced) a frame's work reads 0 nearly always and
    /// 100 ms now and then. The costs learnt from such readings stay
    /// about what the work costs, so the work counted keeps a frame near
    /// its bound: each checkpoint costs 4 µs of the test's own time, and
    /// over the dense chart no frame works more than half again its
    /// bound (the costs used to sink to their floor, a twentieth of the
    /// truth, and a frame with work to do took 20 ms against a bound of
    /// 1 ms).
    #[test]
    fn the_bound_holds_on_a_clock_of_a_tenth_of_a_second() {
        let (song, chart) = dense_chart();
        let player = ddi_engine::player::Player::new(
            &song,
            chart,
            ddi_engine::rules::ddi::ruleset(&ddi_engine::rules::ddi::DdiOptions::default()),
            Default::default(),
        );
        let mut r = RuntimePreview::for_player(&player, "dance-single").unwrap();
        let truth = Cell::new(0f64);
        let clock = || {
            let t = truth.get();
            truth.set(t + 0.000_004);
            (t * 10.).floor() / 10.
        };
        // A frame every 1/120 s of the clock's own time, whatever its work.
        let frame_ends = |n: i32| truth.set(truth.get().max(f64::from(n) / 120.));
        let mut n = 0;
        for _ in 0..20_000 {
            r.prepare(-1., &clock);
            n += 1;
            frame_ends(n);
            if r.available || r.failure().is_some() {
                break;
            }
        }
        assert!(r.available, "{}", r.debug());
        r.start_preloaded();
        let mut worst = 0f64;
        let frames = (player.song_end_time() * 120.).ceil() as i32;
        for frame in 0..=frames {
            let before = truth.get();
            r.prepare(f64::from(frame) / 120. - r.origin, &clock);
            assert!(r.failure().is_none(), "at {frame}: {}", r.debug());
            if frame >= 2000 {
                let (spent, bound) = (truth.get() - before, r.bound_ms / 1000.);
                worst = worst.max(spent / bound);
            }
            n += 1;
            frame_ends(n);
        }
        assert!(worst < 1.5, "a frame worked {worst} times its bound");
    }

    /// A stage's play stepping down its ladder (a match's "At zero life:
    /// Step down"), nothing pressed, the hand beside it at 120 and at 8
    /// frames a second on a clock of the test's own: it plays out what it
    /// was given, rests, and is shown to the play's end, never failing.
    #[test]
    fn the_hand_plays_on_through_a_step_down() {
        hand_through_a_step_down(&[(120., 0.0000005), (8., 0.0000005)]);
    }

    /// The same at 8 frames a second on the real clock, as the desktop's
    /// offscreen stage runs. What the hand prepares in a frame then
    /// depends on the machine's speed (a slow one misses the planner's
    /// deadline, which hides the hand and never blocks the play), so it
    /// is run by hand, not in CI.
    #[test]
    #[ignore = "depends on the machine's speed: the real clock"]
    fn the_hand_plays_on_through_a_step_down_on_the_real_clock() {
        hand_through_a_step_down(&[(8., -1.)]);
    }

    /// What each slice of the hand's work costs on the real clock over
    /// the densest bundled chart at 120 frames a second: run by hand
    /// (`--ignored --nocapture`, release), for the bound's numbers.
    #[test]
    #[ignore = "a measurement on the real clock"]
    fn measure_the_slices_of_the_hands_work() {
        let (song, chart) = dense_chart();
        let player = ddi_engine::player::Player::new(
            &song,
            chart,
            ddi_engine::rules::ddi::ruleset(&ddi_engine::rules::ddi::DdiOptions::default()),
            Default::default(),
        );
        let mut r = RuntimePreview::for_player(&player, "dance-single").unwrap();
        let real = std::time::Instant::now();
        let clock = || real.elapsed().as_secs_f64();
        for _ in 0..200_000 {
            r.prepare(-1., &clock);
            if r.available || r.failure().is_some() {
                break;
            }
        }
        r.start_preloaded();
        let mut steps: Vec<(f64, &'static str)> = Vec::new();
        let mut frames: Vec<(f64, usize, f64)> = Vec::new();
        let mut receives = Vec::new();
        let mut presents = Vec::new();
        let end = player.song_end_time();
        for frame in 0..=(end * 120.).ceil() as i32 {
            let time = f64::from(frame) / 120. - r.origin;
            // The frame as `prepare` does it, each slice timed.
            let ready = r.runtime.as_ref().is_some_and(|x| x.report.ready);
            let now = if ready { time.clamp(0., r.duration) } else { 0. };
            r.last_time = Some(time);
            let ahead = r
                .runtime
                .as_ref()
                .filter(|x| x.report.ready)
                .map(|x| x.report.covered_until - now);
            let budget = frame_budget(1. / 120., ahead);
            let start = clock();
            r.receive(now);
            r.request_motion(now);
            receives.push(clock() - start);
            let mut at = clock();
            let mut n = 0;
            while at - start < budget {
                let kind = if r.planner.stage() != "idle" {
                    r.planner.stage()
                } else {
                    r.runtime.as_ref().map_or("idle", |x| x.stage())
                };
                let Some(ended) = r.step(now, at, &clock) else {
                    break;
                };
                steps.push((ended - at, kind));
                n += 1;
                at = ended;
            }
            frames.push((clock() - start, n, budget));
            let p = clock();
            r.present(time, time.clamp(0., r.duration));
            presents.push(clock() - p);
            assert!(r.failure().is_none(), "{}", r.debug());
        }
        let pct = |v: &mut Vec<f64>, q: f64| {
            v.sort_by(f64::total_cmp);
            v[((v.len() - 1) as f64 * q) as usize] * 1000.
        };
        let mut top: Vec<(usize, &(f64, &str))> = steps.iter().enumerate().collect();
        top.sort_by(|a, b| b.1.0.total_cmp(&a.1.0));
        for (i, (cost, kind)) in top.iter().take(25) {
            let before = steps[i.saturating_sub(1)].1;
            let after = steps.get(i + 1).map_or("-", |s| s.1);
            println!("big step {kind} {:.3} ms ({before} → · → {after})", cost * 1000.);
        }
        for over in [0.25e-3, 0.5e-3, 1e-3, 2e-3] {
            println!(
                "steps over {:.2} ms: {}",
                over * 1000.,
                steps.iter().filter(|s| s.0 > over).count()
            );
        }
        let mut kinds: Vec<&str> = steps.iter().map(|s| s.1).collect();
        kinds.sort();
        kinds.dedup();
        for k in kinds {
            let mut v: Vec<f64> = steps.iter().filter(|s| s.1 == k).map(|s| s.0).collect();
            let n = v.len();
            let mean = v.iter().sum::<f64>() / n as f64 * 1000.;
            println!(
                "step {k}: {n} mean {mean:.3} p99 {:.3} max {:.3} ms",
                pct(&mut v, 0.99),
                pct(&mut v, 1.)
            );
        }
        let mut work: Vec<f64> = frames.iter().map(|f| f.0).collect();
        let over = frames.iter().filter(|f| f.0 > f.2).count();
        let worst_over = frames.iter().map(|f| f.0 - f.2).fold(0., f64::max) * 1000.;
        let counts: Vec<usize> = frames.iter().map(|f| f.1).collect();
        println!(
            "frames {}: work p50 {:.3} p95 {:.3} p99 {:.3} max {:.3} ms; over budget {over}, by {worst_over:.3} ms at most; steps a frame max {}",
            frames.len(),
            pct(&mut work, 0.5),
            pct(&mut work, 0.95),
            pct(&mut work, 0.99),
            pct(&mut work, 1.),
            counts.iter().max().unwrap()
        );
        println!(
            "receive p99 {:.3} max {:.3}; present p99 {:.3} max {:.3} ms",
            pct(&mut receives, 0.99),
            pct(&mut receives, 1.),
            pct(&mut presents, 0.99),
            pct(&mut presents, 1.)
        );
    }

    /// Beatucada's Challenge, the densest bundled single chart.
    fn dense_chart() -> (ddi_chart::Song, usize) {
        let dir =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/songs/beatucada");
        let path = std::fs::read_dir(dir)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .find(|p| p.extension().is_some_and(|e| e == "ssc"))
            .unwrap();
        let song = ddi_library::scan::parse_simfile(&std::fs::read_to_string(path).unwrap(), "ssc")
            .unwrap();
        let chart = song
            .charts
            .iter()
            .position(|c| {
                c.layout == "dance-single"
                    && c.difficulty == ddi_chart::Difficulty::Challenge
                    && c.derivation.is_none()
            })
            .unwrap();
        (song, chart)
    }

    /// Each case a frame rate and what a read of the clock costs in
    /// seconds (negative: the real clock).
    fn hand_through_a_step_down(cases: &[(f64, f64)]) {
        let dir =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/songs/beatucada");
        let path = std::fs::read_dir(dir)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .find(|p| p.extension().is_some_and(|e| e == "ssc"))
            .unwrap();
        let song = ddi_library::scan::parse_simfile(&std::fs::read_to_string(path).unwrap(), "ssc")
            .unwrap();
        let hard = song
            .charts
            .iter()
            .position(|c| {
                c.layout == "dance-single"
                    && c.difficulty == ddi_chart::Difficulty::Hard
                    && c.derivation.is_none()
            })
            .unwrap();
        let real = std::time::Instant::now();
        for &(fps, read) in cases {
            let mut rules =
                ddi_engine::rules::ddi::ruleset(&ddi_engine::rules::ddi::DdiOptions::default());
            rules.fail = ddi_engine::FailPolicy::Immediate;
            let mut player =
                ddi_engine::player::Player::new(&song, hard, rules, Default::default());
            for c in ddi_engine::ladder::below(&song, hard) {
                player.add_rung(&song, c).unwrap();
            }
            let mut r = RuntimePreview::for_player(&player, "dance-single").unwrap();
            player.start(0., 0.);
            let ticks = Cell::new(0.);
            let clock = || {
                if read < 0. {
                    return real.elapsed().as_secs_f64();
                }
                let t = ticks.get();
                ticks.set(t + read);
                t
            };
            // Readied before the play starts, as the prompt does.
            for _ in 0..200_000 {
                r.prepare(-1., &clock);
                if r.available || r.failure().is_some() {
                    break;
                }
            }
            assert!(r.available, "{}", r.debug());
            r.start_preloaded();
            let mut steps = 0;
            let mut given = None;
            let end = player.song_end_time();
            for frame in -(2. * fps) as i32..=(end * fps).ceil() as i32 {
                let t = f64::from(frame) / fps;
                if t >= 0. {
                    player.update_at(t);
                }
                if player.steps().len() != steps {
                    steps = player.steps().len();
                    r.step_down();
                    given.get_or_insert(r.source.len());
                }
                r.prepare(t - r.origin, &clock);
                assert!(
                    r.failure().is_none(),
                    "{fps} {read} at {t} after {steps} steps ({:?}): {}",
                    player.steps(),
                    r.debug()
                );
                if t >= 0. {
                    assert!(r.available, "at {t}: {}", r.debug());
                }
            }
            assert!(steps >= 1, "it stepped down");
            assert_eq!(r.starved_frames, 0);
            // Given nothing past the first step: it rests to the end of the
            // song, the player out on the lowest rung meanwhile.
            assert_eq!(Some(r.source.len()), given);
            assert!(player.gauge_failed_at().is_some());
        }
    }

    /// The hand's preparation on the real clock as a play paces it: a
    /// frame every 1/120 s of real time (slept to), the song's time the
    /// real time, Beatucada's Challenge for 40 s; `DDI_HAND_THREADS=N`
    /// busy threads compete for the CPU meanwhile. Run by hand, release
    /// (`--ignored --nocapture`): what a frame's preparation took (p50,
    /// p95, p99, most), how many frames it took past 2 ms and 4.17 ms (a
    /// quarter and a half of the refresh), and whether the hand kept up.
    #[test]
    #[ignore = "a measurement on the real clock"]
    fn measure_the_hand_paced_in_real_time() {
        let threads: usize = std::env::var("DDI_HAND_THREADS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        let dir =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/songs/beatucada");
        let path = std::fs::read_dir(dir)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .find(|p| p.extension().is_some_and(|e| e == "ssc"))
            .unwrap();
        let song = ddi_library::scan::parse_simfile(&std::fs::read_to_string(path).unwrap(), "ssc")
            .unwrap();
        let chart = song
            .charts
            .iter()
            .position(|c| {
                c.layout == "dance-single"
                    && c.difficulty == ddi_chart::Difficulty::Challenge
                    && c.derivation.is_none()
            })
            .unwrap();
        let player = ddi_engine::player::Player::new(
            &song,
            chart,
            ddi_engine::rules::ddi::ruleset(&ddi_engine::rules::ddi::DdiOptions::default()),
            Default::default(),
        );
        let mut r = RuntimePreview::for_player(&player, "dance-single").unwrap();
        let real = std::time::Instant::now();
        let clock = || real.elapsed().as_secs_f64();
        for _ in 0..200_000 {
            r.prepare(-1., &clock);
            if r.available || r.failure().is_some() {
                break;
            }
        }
        assert!(r.available);
        r.start_preloaded();
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let busy: Vec<_> = (0..threads)
            .map(|_| {
                let stop = stop.clone();
                std::thread::spawn(move || {
                    let mut x = 0u64;
                    while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                        x = x.wrapping_mul(6364136223846793005).wrapping_add(1);
                    }
                    x
                })
            })
            .collect();
        let start = clock();
        let mut work = Vec::new();
        let mut late = 0;
        let mut frame = 0u32;
        let mut failed = None;
        while clock() - start < 40. {
            frame += 1;
            let due = start + f64::from(frame) / 120.;
            let now = clock();
            if now < due {
                std::thread::sleep(std::time::Duration::from_secs_f64(due - now));
            } else if now - due > 1. / 120. {
                late += 1;
            }
            let t = clock() - start;
            let before = clock();
            r.prepare(t - r.origin, &clock);
            work.push((clock() - before) * 1000.);
            if failed.is_none() && (r.failure().is_some() || !r.available) {
                failed = Some((t, r.failure().map(str::to_string), r.starved_frames));
            }
        }
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        for b in busy {
            let _ = b.join();
        }
        let n = work.len();
        let mut sorted = work.clone();
        sorted.sort_by(f64::total_cmp);
        let p = |q: f64| sorted[((n - 1) as f64 * q) as usize];
        println!(
            "threads {threads}: frames {n}, late starts {late}; prepare ms p50 {:.3} p95 {:.3} p99 {:.3} max {:.3}; over 2 ms {}, over 4.17 ms {}; starved {}; stopped {:?}",
            p(0.5),
            p(0.95),
            p(0.99),
            p(1.),
            work.iter().filter(|w| **w > 2.).count(),
            work.iter().filter(|w| **w > 4.17).count(),
            r.starved_frames,
            failed
        );
    }
}
