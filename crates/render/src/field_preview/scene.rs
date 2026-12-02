//! A Settings scene drawn by the field preview (round PX-A,
//! `docs/plans/ui-levels.md`, section 26): a small play of a few notes and
//! the presses that judge them ([`ddi_engine::demo::scene`]), played by the
//! engine's own player under the preview's options and drawn by this
//! renderer as a play draws it, in the preview's skin: the field alone or
//! with the play's HUD around it, the whole screen over a mock background,
//! or a strip of the frames around a note's arrival.
//!
//! A still is the scene at its moment, its skin's effects played in over
//! the second before ([`super::WARM_UP`]); a live picture runs on the
//! chooser's clock, round the scene's loop, at its rate. A strip is made a
//! frame of the play a drawn frame (a renderer's buffers hold one frame's
//! data per submission), each cell kept and copied into the strip.

use ddi_engine::demo::scene::{Framing, GhostLead, Scene, ScenePlay};
use ddi_engine::demo::DemoFrame;
use ddi_engine::player::PlayOptions;
use ddi_engine::rules::RulesetKey;

use super::{FORMAT, FieldPreview, WARM_STEP, WARM_UP};
use crate::background::Backdrop;
use crate::noteskin::NoteLayer;
use crate::scene::{FieldGeometry, Preview, RenderOptions, ScoreDelta};

/// A scene being drawn: its play and what it was made for.
pub(super) struct SceneRun {
    scene: Scene,
    /// Its ruleset's names (the judgments drawn).
    names: ddi_engine::rules::JudgeNames,
    key: (String, PlayOptions, RulesetKey),
    play: ScenePlay,
    /// Scene seconds at its last step (`None`: started again).
    stepped: Option<f64>,
    /// A strip's cells, drawn so far, and the frame of the play each
    /// shows (a live strip's last ones).
    cells: Vec<(wgpu::Texture, i64)>,
    /// A live strip's last frame drawn.
    last_frame: Option<i64>,
    /// Whether the cells are a live strip's (`Some(true)`) or a still's.
    strip_live: Option<bool>,
}

/// How long each frame of a live strip is shown, seconds of the clock:
/// stepped slowly, a frame at a time.
pub const STRIP_STEP: f64 = 0.4;

/// How many frames before and after the still's a live strip steps
/// through.
const STRIP_AROUND: i64 = 3;

impl FieldPreview {
    /// Draws `scene` into the texture, `size` pixels (a chooser's tile,
    /// `ddi_shell::stills`): `clock` `None` a still at its moment, else a
    /// live picture `clock` seconds after it began. Whether the picture
    /// is whole (a strip's still takes a drawn frame a cell).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_scene(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        size: [u32; 2],
        scene: &Scene,
        clock: Option<f64>,
    ) -> bool {
        let limit = device.limits().max_texture_dimension_2d;
        let size = size.map(|v| v.clamp(1, limit));
        self.target.ensure(device, "ddi-field-preview", size, FORMAT);
        self.renderer.set_field_underlay(device, encoder, None);
        let (layout, play, rules) = self.options.demo_key();
        let key = (layout.to_string(), play, rules.clone());
        let fresh = self
            .scene
            .as_ref()
            .is_none_or(|r| r.scene != *scene || r.key != key);
        if fresh {
            let Some(play) = ScenePlay::new(scene, layout, play, rules) else {
                return true;
            };
            self.scene = Some(SceneRun {
                names: play.ruleset().names.clone(),
                scene: scene.clone(),
                key,
                play,
                stepped: None,
                cells: Vec::new(),
                last_frame: None,
                strip_live: None,
            });
        }
        if let Framing::Strip { frames, .. } = scene.framing {
            return self.draw_strip(device, queue, encoder, size, frames.max(1), clock);
        }
        let at = match clock {
            Some(c) => scene.looped(c),
            None => scene.moment_seconds(),
        };
        // A still plays its last second in afresh each time; a live
        // picture goes on, started again round its loop.
        if clock.is_none()
            && let Some(r) = &mut self.scene
        {
            r.stepped = None;
        }
        let step = self.step_scene(at);
        let Some(step) = step else {
            return true;
        };
        let view_size = size.map(|v| v as f32);
        self.render_scene(device, queue, encoder, None, view_size, &step, scene);
        self.frames += 1;
        true
    }

    /// The scene stepped to `at` seconds into its loop, the skin updated
    /// on the way (from its start where it was started again or went
    /// back: the last [`WARM_UP`] seconds a step at a time).
    fn step_scene(&mut self, at: f64) -> Option<DemoFrame> {
        let reverse = self.options.play.scroll.reverse;
        let autoplay = self.options.autoplay_flashes;
        let run = self.scene.as_mut()?;
        run.play.set_autoplay(autoplay);
        let from = match run.stepped {
            Some(s) if s <= at => s,
            _ => {
                if let Some(p) = &mut self.noteskin {
                    p.restart();
                }
                self.renderer.reset_hud();
                // Started again: the play from its start.
                run.play.rewind();
                0.0
            }
        };
        let mut skin = self.noteskin.as_mut();
        let mut step = |t: f64| {
            let s = run.play.step(t);
            if let Some(p) = skin.as_deref_mut() {
                p.update(&s.frame, s.events.iter(), reverse);
            }
            s
        };
        if at - from > ddi_engine::demo::MAX_STEP {
            let mut t = from.max(at - WARM_UP);
            while t < at - WARM_STEP / 2.0 {
                step(t);
                t += WARM_STEP;
            }
        }
        let out = step(at);
        run.stepped = Some(at);
        Some(out)
    }

    /// The scene's frame `step` drawn into `view` (the preview's target
    /// where `None`), `size` pixels, framed as the scene says.
    #[allow(clippy::too_many_arguments)]
    fn render_scene(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: Option<&wgpu::TextureView>,
        [w, h]: [f32; 2],
        step: &DemoFrame,
        scene: &Scene,
    ) {
        let o = &self.options;
        let reverse = o.play.scroll.reverse;
        let ghost = self
            .scene
            .as_ref()
            .and_then(|r| r.play.ghost_lead())
            .map(|g| ghost_delta(g, o.ddi_percent));
        let mut opts = RenderOptions {
            reverse,
            show_deltas: o.show_deltas,
            note_colors: o.note_colors,
            ddi_percent: o.ddi_percent,
            ghost,
            hud_time: Some(step.frame.song_time),
            ..RenderOptions::default()
        };
        let clear = match scene.framing {
            Framing::Screen => {
                opts.place = o.place;
                opts.background = o.background;
                opts.backdrop = Backdrop::image(self.mock);
                opts.frame_aspect = o.frame_aspect;
                opts.field_filter = o.field_filter;
                None
            }
            Framing::Field {
                lane, at, receptors, ..
            }
            | Framing::Strip {
                lane, at, receptors, ..
            } => {
                opts.background = 0.0;
                opts.preview = Some(Preview {
                    geometry: geometry(
                        [w, h],
                        crate::scene::field_span(&self.layout),
                        [lane, at, receptors],
                        reverse,
                    ),
                    receptors: true,
                });
                opts.preview_hud = scene.framing.hud();
                // The tile's own ground shows round the field.
                Some(std::mem::replace(
                    &mut self.renderer.skin.background,
                    wgpu::Color::TRANSPARENT,
                ))
            }
        };
        let view = match view {
            Some(v) => v,
            None => self.target.view().expect("made above"),
        };
        let names = match &self.scene {
            Some(r) => &r.names,
            None => &self.names,
        };
        self.renderer.render(
            device,
            queue,
            encoder,
            view,
            None,
            w as u32,
            h as u32,
            &step.frame,
            &self.layout,
            names,
            opts,
            self.noteskin.as_mut().map(|p| p as &mut dyn NoteLayer),
        );
        if let Some(c) = clear {
            self.renderer.skin.background = c;
        }
    }

    /// The field's geometry a scene's picture `size` big has (its
    /// framing's; the whole screen's as play places it): where its
    /// lyrics go (`crate::lyrics::Place::for_play`).
    pub fn scene_geometry(&self, scene: &Scene, size: [f32; 2]) -> FieldGeometry {
        let span = crate::scene::field_span(&self.layout);
        let reverse = self.options.play.scroll.reverse;
        match scene.framing {
            Framing::Field {
                lane, at, receptors, ..
            }
            | Framing::Strip {
                lane, at, receptors, ..
            } => geometry(size, span, [lane, at, receptors], reverse),
            Framing::Screen => FieldGeometry::placed(size[0], size[1], span, reverse, self.options.place),
        }
    }

    /// A strip: `frames` frames of the play a drawn frame apart, the
    /// middle one the closest to the moment (a note's arrival), side by
    /// side. A still draws one cell a call (whole once every cell is in);
    /// a live strip steps a frame of the play every [`STRIP_STEP`] of the
    /// clock, the newest at the right.
    fn draw_strip(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        size: [u32; 2],
        frames: u8,
        clock: Option<f64>,
    ) -> bool {
        let n = usize::from(frames);
        let cell = [(size[0] / u32::from(frames)).max(1), size[1]];
        // Cells of another size (the card's still, then a tile's), or of
        // the other kind (a still's, a live strip's), are drawn again.
        if let Some(r) = self.scene.as_mut() {
            let other_kind = r.strip_live.replace(clock.is_some()) != Some(clock.is_some());
            let other_size = r.cells.iter().any(|(t, _)| [t.width(), t.height()] != cell);
            if other_kind || other_size {
                r.cells.clear();
                r.last_frame = None;
            }
        }
        let Some(run) = self.scene.as_ref() else {
            return true;
        };
        let scene = run.scene.clone();
        let fps = scene.fps.max(1.0);
        // The frames' grid: the moment falls a third of a frame after the
        // one drawn closest to it, so that, without the snap, no frame
        // shows the note on its receptor.
        let moment = scene.moment_seconds();
        let first = moment - 0.35 / fps - ((n / 2) as f64) / fps;
        let time = |k: i64| first + k as f64 / fps;
        // Which frame of the play the strip ends at now.
        let last = match clock {
            None => n as i64 - 1,
            // Live: round the note's arrival, from a few frames before the
            // still's to a few after (the note coming, on its receptor or
            // not, gone), a frame of the play every step.
            Some(c) => {
                let around = STRIP_AROUND;
                n as i64 - 1 - around + ((c / STRIP_STEP).floor() as i64).rem_euclid(2 * around + 1)
            }
        };
        // The frame to draw now, if any: a still's next cell, a live
        // strip's newest when it moved on.
        let want: Option<i64> = match clock {
            None => {
                let drawn = run.cells.len() as i64;
                (drawn < n as i64).then_some(drawn)
            }
            Some(_) => (run.last_frame != Some(last)).then_some(last),
        };
        if let Some(k) = want {
            let t = time(k).max(0.0);
            // Each frame stepped to from the loop's start, as a play's
            // frames come.
            if let Some(r) = &mut self.scene
                && r.stepped.is_some_and(|s| s > t)
            {
                r.stepped = None;
            }
            let Some(step) = self.step_scene(t) else {
                return true;
            };
            let texture = crate::gpu::texture_2d(
                device,
                "ddi-scene-cell",
                cell,
                FORMAT,
                1,
                wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_SRC,
                &[],
            );
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            let cell_size = cell.map(|v| v as f32);
            self.render_scene(device, queue, encoder, Some(&view), cell_size, &step, &scene);
            self.frames += 1;
            let r = self.scene.as_mut().expect("there");
            // The last `n` drawn, in the order drawn (a live strip round
            // its window again scrolls on).
            r.cells.push((texture, k));
            if r.cells.len() > n {
                r.cells.remove(0);
            }
            r.last_frame = Some(k);
        }
        // The cells side by side, oldest at the left (a live strip's first
        // cells, before `n` are drawn, at the right, the rest still
        // empty).
        let r = self.scene.as_ref().expect("there");
        let Some(target) = self.target.texture() else {
            return true;
        };
        let skip = n.saturating_sub(r.cells.len());
        for (i, (cell_texture, _)) in r.cells.iter().enumerate() {
            let i = i + skip;
            encoder.copy_texture_to_texture(
                cell_texture.as_image_copy(),
                wgpu::TexelCopyTextureInfo {
                    texture: target,
                    mip_level: 0,
                    origin: wgpu::Origin3d {
                        x: i as u32 * cell[0],
                        y: 0,
                        z: 0,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::Extent3d {
                    width: cell[0].min(target.width().saturating_sub(i as u32 * cell[0])),
                    height: cell[1].min(target.height()),
                    depth_or_array_layers: 1,
                },
            );
        }
        clock.is_some() || r.cells.len() >= n
    }
}

/// A field `span` lanes wide on a picture `size` big, a lane `lane` of its
/// width, its middle `at` of the width from the left, the receptors
/// `receptors` of its height from the top (from the bottom under
/// `reverse`).
fn geometry(
    [w, h]: [f32; 2],
    span: f32,
    [lane, at, receptors]: [f32; 3],
    reverse: bool,
) -> FieldGeometry {
    let arrow = (w * lane).max(1.0);
    FieldGeometry {
        arrow,
        left: w * at - arrow * span / 2.0,
        receptor_y: if reverse {
            h * (1.0 - receptors)
        } else {
            h * receptors
        },
        direction: if reverse { -1.0 } else { 1.0 },
        width: w,
        height: h,
    }
}

/// The ghost's lead as the HUD shows it.
fn ghost_delta(lead: GhostLead, percent: bool) -> ScoreDelta {
    match lead {
        GhostLead::Ddi { hundredths, .. } if percent => ScoreDelta::Percent(hundredths as f32 / 100.0),
        GhostLead::Ddi { points, .. } => ScoreDelta::Points(points),
        GhostLead::Value(v) if v.abs() <= 1.0 => ScoreDelta::Percent((v * 100.0) as f32),
        GhostLead::Value(v) => ScoreDelta::Points(v.round() as i64),
    }
}

/// The mock background behind a whole screen's scene, 16:9: a song's
/// picture of our own (a dusk over hills, lights in the sky), brighter and
/// busier than the plate, so that the field's band shows over it. Encoded
/// RGBA rows.
pub fn mock() -> (u32, u32, Vec<u8>) {
    let (w, h) = (320u32, 180u32);
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    // Soft lights: their place, size and color.
    const LIGHTS: [([f32; 2], f32, [f32; 3]); 7] = [
        ([0.12, 0.22], 0.07, [1.0, 0.75, 0.45]),
        ([0.30, 0.12], 0.05, [0.95, 0.55, 0.85]),
        ([0.52, 0.30], 0.09, [1.0, 0.85, 0.55]),
        ([0.70, 0.16], 0.06, [0.6, 0.8, 1.0]),
        ([0.86, 0.28], 0.08, [1.0, 0.6, 0.7]),
        ([0.42, 0.50], 0.05, [0.7, 0.95, 0.9]),
        ([0.94, 0.08], 0.04, [1.0, 0.95, 0.7]),
    ];
    for y in 0..h {
        for x in 0..w {
            let (u, v) = (x as f32 / w as f32, y as f32 / h as f32);
            // A dusk: violet above, coral at the horizon.
            let sky = [
                0.30 + 0.55 * v,
                0.18 + 0.30 * v * v,
                0.55 - 0.15 * v,
            ];
            let mut c = sky;
            for (at, r, color) in LIGHTS {
                let (dx, dy) = ((u - at[0]) * 16.0 / 9.0, v - at[1]);
                let d = (dx * dx + dy * dy).sqrt() / r;
                let glow = (1.0 - d).clamp(0.0, 1.0).powf(1.5) * 0.6 + (-d * d).exp() * 0.25;
                for k in 0..3 {
                    c[k] += glow * color[k];
                }
            }
            // Two lines of hills, the nearer darker.
            let far = 0.66 + 0.06 * (u * 9.0).sin() + 0.03 * (u * 23.0 + 1.0).sin();
            let near = 0.80 + 0.05 * (u * 5.0 + 2.0).sin() + 0.02 * (u * 31.0).sin();
            if v > near {
                c = [0.10, 0.06, 0.16];
            } else if v > far {
                c = [0.22, 0.12, 0.30];
            }
            for k in c {
                rgba.push((k.clamp(0.0, 1.0) * 255.0).round() as u8);
            }
            rgba.push(255);
        }
    }
    (w, h, rgba)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mock_background_is_bright_enough_to_see_the_band_over() {
        let (w, h, rgba) = mock();
        assert_eq!(rgba.len(), (w * h * 4) as usize);
        let lum: Vec<f32> = rgba
            .chunks(4)
            .map(|p| (f32::from(p[0]) + f32::from(p[1]) + f32::from(p[2])) / 765.0)
            .collect();
        let mean = lum.iter().sum::<f32>() / lum.len() as f32;
        let (lo, hi) = lum
            .iter()
            .fold((1.0f32, 0.0f32), |(l, h), v| (l.min(*v), h.max(*v)));
        // A picture with light in it and dark hills: the darker band
        // over it shows wherever the field is put.
        assert!((0.25..0.6).contains(&mean), "{mean}");
        assert!(hi - lo > 0.5, "{lo} {hi}");
    }

    #[test]
    fn a_scenes_field_fills_the_share_of_the_width_it_names() {
        let g = geometry([400.0, 300.0], 4.0, [0.2, 0.5, 0.15], false);
        assert_eq!(g.arrow, 80.0);
        assert_eq!(g.left, 40.0);
        assert_eq!(g.receptor_y, 45.0);
        let r = geometry([400.0, 300.0], 4.0, [0.2, 0.5, 0.15], true);
        assert_eq!(r.receptor_y, 255.0);
        assert_eq!(r.direction, -1.0);
    }
}
