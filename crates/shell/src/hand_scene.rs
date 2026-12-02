//! The dancing hand in a Settings scene (round PX-C,
//! `docs/plans/ui-levels.md`, section 28): the game's own hand, prepared
//! as a play prepares it ([`RuntimePreview`]: its planner and its motion,
//! cooperatively, a slice of each frame), playing the scene's own notes,
//! and drawn by the play's own picture of it ([`Host`]) as the field's
//! underlay, where the scene says: in the frame the settings give it, or
//! behind the field as a Battle stage shows it. With the opponents'
//! miniatures a stage shows beside the field ([`Scene::opponents`]).
//!
//! The hand's motion is prepared once a session for a scene's notes and
//! layout ([`HandLoops`]): a play of them run to the end of the scene's
//! loop on a timeline of its own, sixty frames a second, its poses over
//! the loop kept ([`HandLoop`]), every picture of the hand then sampling
//! them (a still at its moment, a live tile round its loop). Until they
//! are, a picture with the hand waits, never drawn without it nor with a
//! hand of another moment; where the hand cannot play the scene (a layout
//! it does not place, its preparation failed) the picture is the screen
//! without it.

use std::cell::RefCell;
use std::rc::Rc;

use ddi_character::appearance::{Geometry, HandFrame};
use ddi_chart::{Note, NoteKind, Tick, TimingMap};
use ddi_engine::demo::scene::{Scene, SceneHand, SceneKind};
use ddi_render::FieldGeometry;

use crate::dance_runtime::RuntimePreview;
use crate::hand::{Host, Picture, ProceduralPose, Report};

/// Frames a second the loop's poses are kept at.
const FPS: f64 = 60.0;

/// The longest a frame prepares a loop's motion, seconds: a play's frame
/// takes at most 8 ms for it (`dance_runtime`), as one virtual frame of
/// the loop's timeline does here; this many of the real frame's go to
/// them (one virtual frame at the least).
const PREPARE_PER_FRAME: f64 = 0.006;

/// Loops kept for the session: every hand picture plays one scene's
/// notes on one layout, so one in practice.
const KEPT: usize = 2;

/// What a scene's hand is prepared from: its notes, tempo, loop and
/// layout.
#[derive(Clone, Debug, PartialEq)]
struct LoopKey {
    notes: Vec<(i64, u8, SceneKind)>,
    bpm: f64,
    from: i64,
    length: i64,
    layout: String,
}

impl LoopKey {
    fn of(scene: &Scene, layout: &str) -> LoopKey {
        LoopKey {
            notes: scene.notes.iter().map(|n| (n.tick, n.lane, n.kind)).collect(),
            bpm: scene.bpm,
            from: scene.from,
            length: scene.length,
            layout: layout.to_string(),
        }
    }
}

/// Where a loop's preparation is.
enum State {
    /// Its first motion being prepared (the play's prestart).
    Opening,
    /// Its timeline running, its next virtual frame `k` frames past the
    /// loop's start (negative: before it).
    Running(i64),
    Ready,
    Failed(String),
}

/// A scene's hand, prepared and kept: its poses over the scene's loop.
pub struct HandLoop {
    key: LoopKey,
    runtime: RuntimePreview,
    state: State,
    /// The loop's start and length on the hand's timeline (the scene's
    /// song seconds less the hand's origin).
    from: f64,
    length: f64,
    /// Its poses, a frame each, from the loop's start to its end
    /// (`frames + 1`, the last the next loop's start).
    poses: Vec<ProceduralPose>,
    frames: i64,
    /// Seconds of real frames spent preparing it, and the most one took.
    pub spent: f64,
    pub most: f64,
}

impl HandLoop {
    fn new(scene: &Scene, layout: &str) -> Result<HandLoop, String> {
        if !ddi_character::HAND_LAYOUTS.contains(&layout) {
            return Err("the dancing hand does not play this layout".into());
        }
        let mut notes: Vec<Note> = scene
            .notes
            .iter()
            .map(|n| {
                let kind = match n.kind {
                    SceneKind::Tap => NoteKind::Tap,
                    SceneKind::Hold(len) => NoteKind::HoldHead {
                        end: Tick(n.tick + len),
                    },
                    SceneKind::Mine => NoteKind::Mine,
                };
                Note::new(Tick(n.tick), n.lane, kind)
            })
            .collect();
        notes.sort_by_key(|n| (n.tick, n.lane));
        let timing = TimingMap::constant(scene.bpm, 0.0);
        let from = timing.seconds_at(Tick(scene.from));
        let runtime = RuntimePreview::for_notes(&notes, timing, layout)?;
        let length = scene.seconds();
        let frames = (length * FPS).round().max(1.0) as i64;
        Ok(HandLoop {
            key: LoopKey::of(scene, layout),
            from: from - runtime.origin(),
            length,
            runtime,
            state: State::Opening,
            poses: Vec::new(),
            frames,
            spent: 0.0,
            most: 0.0,
        })
    }

    /// Whether its poses are all in.
    pub fn ready(&self) -> bool {
        matches!(self.state, State::Ready)
    }

    /// Why it cannot show, where it cannot.
    pub fn failure(&self) -> Option<&str> {
        match &self.state {
            State::Failed(e) => Some(e),
            _ => None,
        }
    }

    /// The hand's mat.
    pub fn mat(&self) -> Geometry {
        self.runtime.mat()
    }

    /// Prepares on for at most [`PREPARE_PER_FRAME`] of `clock` (host
    /// seconds), a virtual frame of its timeline at a time, each as a
    /// play's frame prepares (its own bound by the clock); at least one.
    fn prepare(&mut self, clock: &dyn Fn() -> f64) {
        let began = clock();
        loop {
            match self.state {
                State::Ready | State::Failed(_) => break,
                State::Opening => {
                    self.runtime.prepare(-1.0, clock);
                    if let Some(e) = self.runtime.failure() {
                        self.state = State::Failed(e.to_string());
                    } else if self.runtime.available {
                        // The first frame on the timeline: its start.
                        let k = ((-self.from) * FPS).ceil() as i64;
                        self.state = State::Running(k);
                    }
                }
                State::Running(k) => {
                    let t = self.from + k as f64 / FPS;
                    self.runtime.prepare(t, clock);
                    if let Some(e) = self.runtime.failure() {
                        self.state = State::Failed(e.to_string());
                    } else if k >= 0 {
                        if !self.runtime.available || self.runtime.starved_frames > 0 {
                            self.state = State::Failed("dancing hand motion buffer exhausted".into());
                        } else {
                            self.poses.push(self.runtime.payload.borrow().clone());
                            self.state = if k >= self.frames {
                                State::Ready
                            } else {
                                State::Running(k + 1)
                            };
                        }
                    } else {
                        self.state = State::Running(k + 1);
                    }
                }
            }
            if clock() - began >= PREPARE_PER_FRAME {
                break;
            }
        }
        let took = (clock() - began).max(0.0);
        self.spent += took;
        self.most = self.most.max(took);
    }

    /// Its pose `seconds` into the scene's loop (round it).
    pub fn pose_at(&self, seconds: f64) -> Option<&ProceduralPose> {
        if !self.ready() {
            return None;
        }
        let k = (seconds.rem_euclid(self.length) * FPS).round() as usize;
        self.poses.get(k.min(self.poses.len().saturating_sub(1)))
    }
}

/// The scenes' hands prepared this session ([`HandLoop`]).
#[derive(Default)]
pub struct HandLoops {
    loops: Vec<HandLoop>,
    /// Why a scene's hand could not be made, the first time.
    pub refused: Option<String>,
}

/// A scene's hand as it stands now ([`HandLoops::get`]).
pub enum Prepared<'a> {
    /// Prepared: draw it.
    Ready(&'a HandLoop),
    /// Not yet: the picture waits.
    Waiting,
    /// It cannot show: the picture is the screen without it.
    Absent,
}

impl HandLoops {
    /// `scene`'s hand on `layout`, its preparation stepped on this frame
    /// where it is not ready (`clock` host seconds; made the first time
    /// it is asked for).
    pub fn get(&mut self, scene: &Scene, layout: &str, clock: &dyn Fn() -> f64) -> Prepared<'_> {
        let key = LoopKey::of(scene, layout);
        let at = match self.loops.iter().position(|l| l.key == key) {
            Some(i) => i,
            None => match HandLoop::new(scene, layout) {
                Ok(l) => {
                    if self.loops.len() >= KEPT {
                        self.loops.remove(0);
                    }
                    self.loops.push(l);
                    self.loops.len() - 1
                }
                Err(e) => {
                    self.refused.get_or_insert(e);
                    return Prepared::Absent;
                }
            },
        };
        let l = &mut self.loops[at];
        if !l.ready() && l.failure().is_none() {
            l.prepare(clock);
        }
        if l.failure().is_some() {
            return Prepared::Absent;
        }
        if l.ready() {
            Prepared::Ready(&self.loops[at])
        } else {
            Prepared::Waiting
        }
    }

    /// Whether a loop is being prepared (frames go on meanwhile).
    pub fn preparing(&self) -> bool {
        self.loops.iter().any(|l| !l.ready() && l.failure().is_none())
    }

    /// The loops' preparation so far, for the costs' measures: each one's
    /// readiness, the seconds it took and the most one frame took.
    pub fn report(&self) -> Vec<(bool, f64, f64, Option<String>)> {
        self.loops
            .iter()
            .map(|l| (l.ready(), l.spent, l.most, l.failure().map(str::to_string)))
            .collect()
    }
}

/// A picture's hand drawn: the play's own picture of it ([`Host`]), one a
/// preview (its buffers hold one drawing a submission).
#[derive(Default)]
pub struct HandDraw {
    host: Host,
    payload: Option<Rc<RefCell<ProceduralPose>>>,
    report: Rc<RefCell<Report>>,
}

impl HandDraw {
    /// `hand`'s pose `seconds` into its loop drawn for a picture `size`
    /// pixels where `place` puts it beside a field of `geo` (`layout`'s
    /// span, read `reverse`), the settings' `frame`; `clock` the picture's
    /// own seconds (the hand's sway, its mat's lights). Its texture and
    /// where it goes, `[x, y, width, height]`.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        hand: &HandLoop,
        seconds: f64,
        clock: f64,
        place: (SceneHand, HandFrame),
        size: [u32; 2],
        geo: &FieldGeometry,
        span: f32,
        reverse: bool,
    ) -> Option<(&wgpu::Texture, [f32; 4])> {
        let pose = hand.pose_at(seconds)?.clone();
        let payload = match &self.payload {
            Some(p) => {
                *p.borrow_mut() = pose;
                p.clone()
            }
            None => {
                let p = Rc::new(RefCell::new(pose));
                self.payload = Some(p.clone());
                p
            }
        };
        let look = crate::dance::gameplay_look();
        let mut camera = look.camera;
        let rect = rect_for(place, size, geo, span, reverse);
        if place.0 == SceneHand::BehindField {
            camera[2] = crate::dance::behind_field_distance(camera[2], rect[2], rect[3]);
        }
        self.host.set(Some(Picture {
            mat: hand.mat(),
            ground_y: Some(0.98),
            appearance: Some(look.appearance),
            procedural: Some(payload),
            rect,
            playing: true,
            seconds: clock as f32,
            yaw: camera[0],
            pitch: camera[1],
            distance: camera[2],
            report: self.report.clone(),
        }));
        self.host.draw(device, queue, encoder);
        if self.report.borrow().error.is_some() {
            return None;
        }
        self.host.texture().map(|t| (t, rect))
    }
}

/// The logical pixels of a play screen this tall a picture stands for
/// (its HUD's and the hand frame's margins are a screen's).
const SCREEN_TALL: f32 = 720.0;

/// Where `place` puts the hand in a picture `size` pixels: the settings'
/// `frame` on a screen of the picture's shape, or behind the field
/// (`crate::play_view::behind_field`).
fn rect_for(
    (place, frame): (SceneHand, HandFrame),
    size: [u32; 2],
    geo: &FieldGeometry,
    span: f32,
    reverse: bool,
) -> [f32; 4] {
    let ratio = (size[1] as f32 / SCREEN_TALL).max(0.01);
    match place {
        SceneHand::Frame => {
            let logical = size.map(|v| (v as f32 / ratio).round().max(1.0) as u32);
            frame.rect(logical).map(|v| v * ratio)
        }
        SceneHand::BehindField => crate::play_view::behind_field(geo, span, reverse, ratio, None),
    }
}

/// The opponents' miniatures a stage shows beside a field of `geo` in a
/// picture `size` pixels, `n` of them, each the scene's own `frame` (every
/// other one mirrored, each its own life and combo, so that they differ).
pub fn miniatures(
    n: u8,
    frame: &ddi_engine::frame::Frame,
    size: [u32; 2],
    geo: &FieldGeometry,
    span: f32,
    reverse: bool,
) -> Vec<ddi_render::scene::Miniature> {
    if n == 0 {
        return Vec::new();
    }
    let ratio = (size[1] as f32 / SCREEN_TALL).max(0.01);
    let Some(fields) = crate::opponents::arrange_up_to(usize::from(n), usize::MAX, geo, span, reverse, ratio, &[])
    else {
        return Vec::new();
    };
    const LIFE: [f32; 8] = [0.82, 0.55, 0.94, 0.38, 0.7, 0.62, 0.88, 0.47];
    const COMBO: [u32; 8] = [42, 7, 118, 0, 23, 64, 3, 90];
    fields
        .slots
        .iter()
        .enumerate()
        .map(|(i, slot)| {
            let mut f = frame.clone();
            if i % 2 == 1 {
                let last = f.lanes.saturating_sub(1);
                for note in &mut f.notes {
                    note.lane = last - note.lane.min(last);
                }
                f.receptors.reverse();
            }
            f.life = LIFE[i % LIFE.len()];
            f.combo = COMBO[i % COMBO.len()];
            f.judgement = None;
            ddi_render::scene::Miniature {
                frame: f,
                geometry: slot.field,
                panel: slot.panel,
                seat: slot.seat,
                combo: true,
                plain: false,
                fit_combo: false,
                battle: None,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ddi_engine::demo::scene::{Framing, SceneNote};

    const B: i64 = 48;

    /// Two copies of a stream with a jump at each end, the loop the
    /// second (as Settings' hand scenes are).
    fn scene() -> Scene {
        let pat: &[(i64, u8)] = &[(0, 0), (B / 2, 1), (B, 2), (3 * B / 2, 3), (3 * B, 0), (3 * B, 3)];
        let notes = (0..2)
            .flat_map(|k| {
                pat.iter().map(move |&(t, lane)| SceneNote {
                    tick: B + k * 4 * B + t,
                    lane,
                    kind: SceneKind::Tap,
                })
            })
            .collect();
        let mut s = Scene::new(150.0, notes, Vec::new(), 4 * B, B + 4 * B + 3 * B, Framing::Screen);
        s.from = B + 4 * B;
        s.hand = Some(SceneHand::Frame);
        s
    }

    /// The host's clock, as a frame reads it (the hand's own preparation
    /// keeps to its share of a frame by it).
    fn clock() -> impl Fn() -> f64 {
        let start = std::time::Instant::now();
        move || start.elapsed().as_secs_f64()
    }

    /// The hand's loop is prepared over frames, then kept: a pose a
    /// frame of its loop, every later ask ready at once.
    #[test]
    fn a_scenes_hand_is_prepared_once_and_kept() {
        let (mut loops, scene, clock) = (HandLoops::default(), scene(), clock());
        let mut frames = 0;
        loop {
            match loops.get(&scene, "dance-single", &clock) {
                Prepared::Ready(l) => {
                    assert_eq!(l.poses.len() as i64, l.frames + 1);
                    assert!(l.pose_at(scene.moment_seconds()).is_some());
                    break;
                }
                Prepared::Waiting => frames += 1,
                Prepared::Absent => panic!("{:?}", loops.report()),
            }
            assert!(frames < 10_000, "never ready");
        }
        assert!(frames > 1, "prepared over several frames: {frames}");
        assert!(matches!(loops.get(&scene, "dance-single", &clock), Prepared::Ready(_)));
        assert_eq!(loops.loops.len(), 1);
    }

    /// Where the hand does not play the layout, the picture goes without
    /// it, at once.
    #[test]
    fn a_layout_the_hand_does_not_play_is_absent() {
        let (mut loops, scene, clock) = (HandLoops::default(), scene(), clock());
        assert!(matches!(loops.get(&scene, "kb7-single", &clock), Prepared::Absent));
        assert!(loops.refused.is_some());
    }
}
